//! Working calendar: which week days are working days plus explicit holidays.
//!
//! The scheduling engine works in "working day indices": index 0 is the first
//! working day on/after the project start date, index 1 the next working day and
//! so on. Non working days and holidays are simply not part of that index space,
//! which is exactly how MS Project measures day based durations.

use crate::date::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkCalendar {
    /// Index 0 = Sunday ... 6 = Saturday. `true` means a working day.
    pub work_days: [bool; 7],
    pub holidays: BTreeSet<Date>,
}

impl Default for WorkCalendar {
    fn default() -> Self {
        // MS Project "Standard" calendar: Monday - Friday.
        let mut work_days = [false; 7];
        for d in 1..=5 {
            work_days[d] = true;
        }
        WorkCalendar {
            work_days,
            holidays: BTreeSet::new(),
        }
    }
}

impl WorkCalendar {
    pub fn new(work_days: [bool; 7], holidays: Vec<Date>) -> Self {
        WorkCalendar {
            work_days,
            holidays: holidays.into_iter().collect(),
        }
    }

    pub fn from_weekdays(days: &[u32], holidays: Vec<Date>) -> Self {
        let mut work_days = [false; 7];
        for d in days {
            if (*d as usize) < 7 {
                work_days[*d as usize] = true;
            }
        }
        Self::new(work_days, holidays)
    }

    pub fn working_weekdays(&self) -> Vec<u32> {
        (0..7)
            .filter(|i| self.work_days[*i])
            .map(|i| i as u32)
            .collect()
    }

    pub fn has_any_working_day(&self) -> bool {
        self.work_days.iter().any(|w| *w)
    }

    pub fn is_working(&self, d: Date) -> bool {
        self.work_days[d.weekday() as usize] && !self.holidays.contains(&d)
    }

    /// First working day on or after `d`.
    pub fn next_working(&self, d: Date) -> Date {
        let mut cur = d;
        // A calendar with no working day would loop forever; callers validate first.
        for _ in 0..(366 * 20) {
            if self.is_working(cur) {
                return cur;
            }
            cur = cur.add_days(1);
        }
        cur
    }

    /// Last working day on or before `d`.
    pub fn prev_working(&self, d: Date) -> Date {
        let mut cur = d;
        for _ in 0..(366 * 20) {
            if self.is_working(cur) {
                return cur;
            }
            cur = cur.add_days(-1);
        }
        cur
    }

    /// Date of working day index `idx` counted from `start`.
    /// Index 0 is the first working day on/after `start`. Negative indices walk
    /// backwards in working days.
    pub fn date_of_index(&self, start: Date, idx: i64) -> Date {
        let base = self.next_working(start);
        if idx >= 0 {
            let mut cur = base;
            let mut left = idx;
            while left > 0 {
                cur = self.next_working(cur.add_days(1));
                left -= 1;
            }
            cur
        } else {
            let mut cur = base;
            let mut left = -idx;
            while left > 0 {
                cur = self.prev_working(cur.add_days(-1));
                left -= 1;
            }
            cur
        }
    }

    /// Working day index of `date` counted from `start`.
    /// Returns a negative index for dates before the first working day.
    pub fn index_of_date(&self, start: Date, date: Date) -> i64 {
        let base = self.next_working(start);
        if date >= base {
            let mut cur = base;
            let mut idx = 0i64;
            while cur < date {
                cur = self.next_working(cur.add_days(1));
                if cur <= date {
                    idx += 1;
                } else {
                    // `date` is not a working day: it belongs to the previous index.
                    break;
                }
            }
            idx
        } else {
            let mut cur = base;
            let mut idx = 0i64;
            while cur > date {
                cur = self.prev_working(cur.add_days(-1));
                idx -= 1;
            }
            idx
        }
    }

    /// Number of working days in the inclusive range `[a, b]`.
    pub fn count_working(&self, a: Date, b: Date) -> i64 {
        if b < a {
            return -self.count_working(b, a);
        }
        let mut cur = a;
        let mut n = 0i64;
        while cur <= b {
            if self.is_working(cur) {
                n += 1;
            }
            cur = cur.add_days(1);
        }
        n
    }

    /// Convert a duration expressed in calendar days to working days.
    pub fn calendar_days_to_working(&self, start: Date, days: i64) -> i64 {
        if days <= 0 {
            return 0;
        }
        let end = start.add_days(days - 1);
        self.count_working(start, end).max(0)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CalendarDto {
    #[serde(default = "default_weekdays")]
    work_days: Vec<u32>,
    #[serde(default)]
    holidays: Vec<Date>,
}

fn default_weekdays() -> Vec<u32> {
    vec![1, 2, 3, 4, 5]
}

impl Serialize for WorkCalendar {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        CalendarDto {
            work_days: self.working_weekdays(),
            holidays: self.holidays.iter().copied().collect(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for WorkCalendar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let dto = CalendarDto::deserialize(d)?;
        Ok(WorkCalendar::from_weekdays(&dto.work_days, dto.holidays))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        Date::new(y, m, day)
    }

    #[test]
    fn six_day_week_skips_sunday() {
        let cal = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5, 6], vec![]);
        // 2026-12-05 is a Saturday, 12-06 Sunday.
        assert!(cal.is_working(d(2026, 12, 5)));
        assert!(!cal.is_working(d(2026, 12, 6)));
        assert_eq!(cal.next_working(d(2026, 12, 6)), d(2026, 12, 7));
    }

    #[test]
    fn holiday_is_skipped() {
        let cal = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![d(2026, 12, 2)]);
        let start = d(2026, 12, 1);
        assert_eq!(cal.date_of_index(start, 0), d(2026, 12, 1));
        assert_eq!(cal.date_of_index(start, 1), d(2026, 12, 3));
        assert_eq!(cal.index_of_date(start, d(2026, 12, 3)), 1);
    }

    #[test]
    fn index_roundtrip() {
        let cal = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5, 6], vec![]);
        let start = d(2026, 12, 1);
        for i in 0..40 {
            let date = cal.date_of_index(start, i);
            assert_eq!(cal.index_of_date(start, date), i, "index {i} -> {date}");
        }
    }
}
