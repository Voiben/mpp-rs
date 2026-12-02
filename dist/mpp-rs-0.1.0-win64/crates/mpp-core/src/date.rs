//! Proleptic Gregorian calendar date, dependency free.
//!
//! Uses Howard Hinnant's `days_from_civil` / `civil_from_days` algorithms so the
//! crate does not need a date library and stays deterministic across platforms.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

impl Date {
    pub const fn new(y: i32, m: u32, d: u32) -> Self {
        Date { y, m, d }
    }

    pub fn from_epoch_day(z: i64) -> Self {
        let (y, m, d) = civil_from_days(z);
        Date { y, m, d }
    }

    pub fn epoch_day(&self) -> i64 {
        days_from_civil(self.y, self.m, self.d)
    }

    /// 0 = Sunday, 1 = Monday, ... 6 = Saturday (same convention as the app's
    /// `calendar.workDays`).
    pub fn weekday(&self) -> u32 {
        ((self.epoch_day() + 4).rem_euclid(7)) as u32
    }

    pub fn add_days(&self, n: i64) -> Self {
        Self::from_epoch_day(self.epoch_day() + n)
    }

    pub fn is_valid(&self) -> bool {
        if !(1..=12).contains(&self.m) || !(1900..=2999).contains(&self.y) {
            return false;
        }
        (1..=days_in_month(self.y, self.m)).contains(&self.d)
    }

    pub fn to_iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }

    /// Accepts `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM[:SS]`, `YYYY/MM/DD`,
    /// `DD/MM/YYYY` and `DD-MM-YYYY`.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let date_part = s.split(['T', ' ']).next().unwrap_or(s);

        if let Some((y, m, d)) = split3(date_part, '-') {
            if y.len() == 4 {
                return valid(y, m, d);
            }
            // DD-MM-YYYY
            return valid(d, m, y);
        }
        if let Some((y, m, d)) = split3(date_part, '/') {
            if y.len() == 4 {
                return valid(y, m, d);
            }
            return valid(d, m, y);
        }
        None
    }

    /// Number of whole days from `self` to `other` (positive when other is later).
    pub fn days_until(&self, other: Date) -> i64 {
        other.epoch_day() - self.epoch_day()
    }
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn split3(s: &str, sep: char) -> Option<(&str, &str, &str)> {
    let mut it = s.split(sep);
    let a = it.next()?;
    let b = it.next()?;
    let c = it.next()?;
    if it.next().is_some() {
        return None;
    }
    Some((a, b, c))
}

fn valid(y: &str, m: &str, d: &str) -> Option<Date> {
    let date = Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if date.is_valid() {
        Some(date)
    } else {
        None
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((if m <= 2 { y + 1 } else { y }) as i32, m as u32, d as u32)
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_iso())
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_iso())
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Date::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid date: {s}")))
    }
}

/// Day type used by MS Project week days: 1 = Sunday ... 7 = Saturday.
pub fn day_type_to_index(day_type: u32) -> Option<usize> {
    match day_type {
        1..=7 => Some((day_type - 1) as usize),
        _ => None,
    }
}

pub fn index_to_day_type(idx: usize) -> u32 {
    idx as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_epoch_days() {
        for z in [-25_000i64, -1, 0, 1, 20_000, 100_000] {
            assert_eq!(Date::from_epoch_day(z).epoch_day(), z);
        }
    }

    #[test]
    fn known_dates() {
        let d = Date::new(2026, 12, 1);
        assert_eq!(d.weekday(), 2); // Tuesday
        assert_eq!(d.add_days(7), Date::new(2026, 12, 8));
        assert_eq!(Date::new(1970, 1, 1).weekday(), 4); // Thursday
        assert_eq!(Date::new(2024, 2, 29).add_days(1), Date::new(2024, 3, 1));
    }

    #[test]
    fn parse_formats() {
        assert_eq!(Date::parse("2026-12-01"), Some(Date::new(2026, 12, 1)));
        assert_eq!(
            Date::parse("2026-12-01T08:00:00"),
            Some(Date::new(2026, 12, 1))
        );
        assert_eq!(Date::parse("01/12/2026"), Some(Date::new(2026, 12, 1)));
        assert_eq!(Date::parse("2026-02-30"), None);
    }
}
