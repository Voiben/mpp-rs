//! MS Project XML (MSPDI) import and export.
//!
//! Import is tolerant: missing optional elements fall back to sane defaults and
//! problems are surfaced as warnings instead of aborting the whole file.
//! Export writes a `SaveVersion 14` document that Microsoft Project, ProjectLibre
//! and MPXJ all open natively.

use crate::xml::{self, Node};
use anyhow::{bail, Context, Result};
use mpp_core::{
    schedule, ConstraintType, Date, LinkType, Project, Task, TaskKind, WorkCalendar,
};
use std::collections::HashMap;

pub const DEFAULT_MINUTES_PER_DAY: i64 = 480;
pub const DEFAULT_DAYS_PER_MONTH: i64 = 20;

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct ImportReport {
    pub warnings: Vec<String>,
    pub task_count: usize,
    pub link_count: usize,
    pub holiday_count: usize,
}

pub fn import(xml_text: &str) -> Result<(Project, ImportReport)> {
    let doc = xml::parse_document(xml_text).map_err(|e| anyhow::anyhow!("XML: {e}"))?;
    let root = doc
        .child("Project")
        .context("không tìm thấy phần tử <Project> (đây có phải MS Project XML?)")?;

    let mut report = ImportReport::default();

    let name = root
        .text_of("Name")
        .filter(|s| !s.is_empty())
        .or_else(|| root.text_of("Title"))
        .unwrap_or("Dự án nhập từ MS Project")
        .to_string();

    let start_date = root
        .text_of("StartDate")
        .and_then(Date::parse)
        .context("thiếu hoặc sai <StartDate>")?;

    let minutes_per_day = root
        .int_of("MinutesPerDay")
        .filter(|v| *v > 0)
        .unwrap_or(DEFAULT_MINUTES_PER_DAY);

    let calendar_uid = root.int_of("CalendarUID").unwrap_or(1);

    let calendar = import_calendar(root, calendar_uid, &mut report);

    let mut project = Project::new(slug(&name), name.clone(), start_date);
    project.name = name;
    project.company = root.text_of("Company").unwrap_or("").to_string();
    project.calendar = calendar;

    // ---- Tasks ---------------------------------------------------------
    let Some(tasks_node) = root.child("Tasks") else {
        bail!("không tìm thấy <Tasks>");
    };

    let mut uid_to_id: HashMap<i64, String> = HashMap::new();
    let mut order: Vec<(i64, Task, Vec<(i64, LinkType, i64)>)> = Vec::new();

    for node in tasks_node.children_named("Task") {
        let uid = node.int_of("UID").unwrap_or(0);
        if uid == 0 {
            continue; // project summary row
        }
        if node.bool_of("IsNull").unwrap_or(false) {
            continue;
        }
        let name = node.text_of("Name").unwrap_or("").to_string();
        if name.trim().is_empty() && node.int_of("Duration").unwrap_or(0) == 0 {
            // completely empty row
        }

        let outline_level = node.int_of("OutlineLevel").unwrap_or(1).max(1);
        let level = (outline_level - 1) as u32;
        let is_summary = node.bool_of("Summary").unwrap_or(false);
        let is_milestone = node.bool_of("Milestone").unwrap_or(false);

        let duration_days = match node.text_of("Duration") {
            Some(d) => parse_duration_days(d, minutes_per_day),
            None => 0,
        };

        let kind = if is_summary {
            TaskKind::Summary
        } else if is_milestone || duration_days == 0 {
            TaskKind::Milestone
        } else {
            TaskKind::Task
        };

        let percent = node.num_of("PercentComplete").unwrap_or(0.0);

        let (constraint_type, constraint_date) = import_constraint(node);

        let id = format!("t{uid}");
        uid_to_id.insert(uid, id.clone());

        let mut links = Vec::new();
        for pl in node.children_named("PredecessorLink") {
            let puid = pl.int_of("PredecessorUID").unwrap_or(-1);
            if puid < 0 {
                continue;
            }
            let lt = LinkType::from_mspdi(pl.int_of("Type").unwrap_or(1) as u32);
            let lag = pl
                .num_of("LinkLag")
                .map(|tenths| lag_tenths_to_days(tenths, minutes_per_day))
                .unwrap_or(0);
            links.push((puid, lt, lag));
        }

        let task = Task {
            id: id.clone(),
            level,
            kind,
            name,
            duration_days,
            links: Vec::new(),
            resources: Vec::new(),
            percent_complete: percent,
            note: node.text_of("Notes").unwrap_or("").to_string(),
            constraint_type,
            constraint_date,
        };

        order.push((uid, task, links));
    }

    // Second pass: resolve predecessor UIDs into ids.
    let mut tasks = Vec::with_capacity(order.len());
    for (uid, mut task, raw_links) in order {
        for (puid, lt, lag) in raw_links {
            match uid_to_id.get(&puid) {
                Some(pid) => {
                    task.links.push(mpp_core::Link::new(pid.clone(), lt, lag));
                    report.link_count += 1;
                }
                None => report
                    .warnings
                    .push(format!("Task UID {uid}: tiền nhiệm UID {puid} không tồn tại")),
            }
        }
        tasks.push(task);
    }

    report.task_count = tasks.len();
    project.tasks = tasks;

    Ok((project, report))
}

fn import_calendar(root: &Node, calendar_uid: i64, report: &mut ImportReport) -> WorkCalendar {
    let mut cal = WorkCalendar::default();
    let Some(calendars) = root.child("Calendars") else {
        report
            .warnings
            .push("XML không có <Calendars>, dùng lịch mặc định Thứ 2 - Thứ 6.".into());
        return cal;
    };

    let chosen = calendars
        .children_named("Calendar")
        .find(|c| c.int_of("UID") == Some(calendar_uid))
        .or_else(|| calendars.children_named("Calendar").next());

    let Some(calendar) = chosen else {
        report.warnings.push("Không có <Calendar> nào.".into());
        return cal;
    };

    let mut work_days = [false; 7];
    let mut any = false;
    if let Some(week_days) = calendar.child("WeekDays") {
        for wd in week_days.children_named("WeekDay") {
            let Some(day_type) = wd.int_of("DayType") else {
                continue;
            };
            if let Some(idx) = mpp_core::date::day_type_to_index(day_type as u32) {
                let working = wd.bool_of("DayWorking").unwrap_or(false);
                work_days[idx] = working;
                if working {
                    any = true;
                }
            }
        }
    }
    if any {
        cal.work_days = work_days;
    } else {
        report
            .warnings
            .push("Lịch XML không có ngày làm việc, dùng mặc định Thứ 2 - Thứ 6.".into());
    }

    if let Some(exceptions) = calendar.child("Exceptions") {
        for ex in exceptions.children_named("Exception") {
            if let Some(tp) = ex.child("TimePeriod") {
                let from = tp.text_of("FromDate").and_then(Date::parse);
                let to = tp.text_of("ToDate").and_then(Date::parse).or(from);
                if let (Some(from), Some(to)) = (from, to) {
                    let mut cur = from;
                    let mut guard = 0;
                    while cur <= to && guard < 400 {
                        cal.holidays.insert(cur);
                        report.holiday_count += 1;
                        cur = cur.add_days(1);
                        guard += 1;
                    }
                }
            } else if let Some(from) = ex.text_of("OccurrenceDate").and_then(Date::parse) {
                cal.holidays.insert(from);
                report.holiday_count += 1;
            }
        }
    }

    cal
}

fn import_constraint(node: &Node) -> (Option<ConstraintType>, Option<Date>) {
    let ct = node
        .int_of("ConstraintType")
        .and_then(|v| ConstraintType::from_mspdi(v as u32));
    let cd = node.text_of("ConstraintDate").and_then(Date::parse);
    match (ct, cd) {
        (Some(ConstraintType::Asap), _) => (None, None),
        (Some(t), Some(d)) => (Some(t), Some(d)),
        _ => (None, None),
    }
}

/// `PT16H0M0S` -> working days, rounding up like the reference tool.
pub fn parse_duration_days(text: &str, minutes_per_day: i64) -> i64 {
    let t = text.trim();
    if t.is_empty() {
        return 0;
    }
    if let Ok(v) = t.parse::<f64>() {
        return v.round().max(0.0) as i64;
    }
    let body = t
        .strip_prefix("PT")
        .or_else(|| t.strip_prefix("Pt"))
        .or_else(|| t.strip_prefix("pt"))
        .or_else(|| t.strip_prefix('P'))
        .unwrap_or(t);

    let mut days = 0f64;
    let mut hours = 0f64;
    let mut minutes = 0f64;
    let mut seconds = 0f64;
    let mut num = String::new();
    for c in body.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' {
            num.push(c);
            continue;
        }
        let v: f64 = num.parse().unwrap_or(0.0);
        num.clear();
        match c.to_ascii_uppercase() {
            'D' => days = v,
            'H' => hours = v,
            'M' => minutes = v,
            'S' => seconds = v,
            _ => {}
        }
    }
    let mpd = minutes_per_day.max(1) as f64;
    let total = days * mpd + hours * 60.0 + minutes + seconds / 60.0;
    if total <= 0.0 {
        0
    } else {
        (total / mpd).ceil() as i64
    }
}

/// MSPDI stores lag in tenths of a minute.
pub fn lag_tenths_to_days(tenths: f64, minutes_per_day: i64) -> i64 {
    let minutes = tenths / 10.0;
    let mpd = minutes_per_day.max(1) as f64;
    if minutes >= 0.0 {
        (minutes / mpd).ceil() as i64
    } else {
        -((minutes.abs() / mpd).ceil() as i64)
    }
}

pub fn lag_days_to_tenths(days: i64, minutes_per_day: i64) -> i64 {
    days * minutes_per_day * 10
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

pub fn export(project: &Project) -> String {
    let res = schedule(project);
    let mpd = DEFAULT_MINUTES_PER_DAY;
    let mut s = String::with_capacity(4096 + project.tasks.len() * 400);

    let finish = res
        .project_finish
        .map(|d| format!("{}T17:00:00", d.to_iso()))
        .unwrap_or_else(|| format!("{}T17:00:00", project.start_date.to_iso()));

    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    s.push_str("<Project xmlns=\"http://schemas.microsoft.com/project\">\n");
    push(&mut s, 1, "SaveVersion", "14");
    push(&mut s, 1, "Name", &project.name);
    push(&mut s, 1, "Title", &project.name);
    push(&mut s, 1, "Company", &project.company);
    push(&mut s, 1, "Manager", "");
    push(
        &mut s,
        1,
        "StartDate",
        &format!("{}T08:00:00", project.start_date.to_iso()),
    );
    push(&mut s, 1, "FinishDate", &finish);
    push(
        &mut s,
        1,
        "CurrentDate",
        &format!("{}T08:00:00", project.start_date.to_iso()),
    );
    push(&mut s, 1, "ScheduleFromStart", "1");
    push(&mut s, 1, "MinutesPerDay", &mpd.to_string());
    push(&mut s, 1, "MinutesPerWeek", &(mpd * 5).to_string());
    push(&mut s, 1, "DaysPerMonth", &DEFAULT_DAYS_PER_MONTH.to_string());
    push(&mut s, 1, "DefaultStartTime", "08:00:00");
    push(&mut s, 1, "DefaultFinishTime", "17:00:00");
    push(&mut s, 1, "CalendarUID", "1");

    // Calendars
    s.push_str("  <Calendars>\n    <Calendar>\n");
    push(&mut s, 3, "UID", "1");
    push(&mut s, 3, "Name", "Standard");
    push(&mut s, 3, "IsBaseCalendar", "1");
    s.push_str("      <WeekDays>\n");
    for (idx, working) in project.calendar.work_days.iter().enumerate() {
        s.push_str("        <WeekDay>\n");
        push(
            &mut s,
            5,
            "DayType",
            &mpp_core::date::index_to_day_type(idx).to_string(),
        );
        push(&mut s, 5, "DayWorking", if *working { "1" } else { "0" });
        if *working {
            s.push_str("          <WorkingTimes>\n");
            s.push_str("            <WorkingTime><FromTime>08:00:00</FromTime><ToTime>12:00:00</ToTime></WorkingTime>\n");
            s.push_str("            <WorkingTime><FromTime>13:00:00</FromTime><ToTime>17:00:00</ToTime></WorkingTime>\n");
            s.push_str("          </WorkingTimes>\n");
        }
        s.push_str("        </WeekDay>\n");
    }
    s.push_str("      </WeekDays>\n");
    if !project.calendar.holidays.is_empty() {
        s.push_str("      <Exceptions>\n");
        for h in &project.calendar.holidays {
            s.push_str("        <Exception>\n");
            push(&mut s, 5, "Name", "Nghỉ lễ");
            s.push_str("          <TimePeriod>\n");
            push(&mut s, 6, "FromDate", &format!("{}T00:00:00", h.to_iso()));
            push(&mut s, 6, "ToDate", &format!("{}T23:59:59", h.to_iso()));
            s.push_str("          </TimePeriod>\n");
            push(&mut s, 5, "DayWorking", "0");
            s.push_str("        </Exception>\n");
        }
        s.push_str("      </Exceptions>\n");
    }
    s.push_str("    </Calendar>\n  </Calendars>\n");

    // Tasks
    s.push_str("  <Tasks>\n");
    // Project summary task (UID 0), expected by MS Project.
    s.push_str("    <Task>\n");
    push(&mut s, 3, "UID", "0");
    push(&mut s, 3, "ID", "0");
    push(&mut s, 3, "Name", &project.name);
    push(&mut s, 3, "Type", "0");
    push(&mut s, 3, "IsNull", "0");
    push(&mut s, 3, "OutlineLevel", "0");
    push(&mut s, 3, "Summary", "1");
    push(
        &mut s,
        3,
        "Duration",
        &format!("PT{}M", res.project_duration * mpd),
    );
    push(&mut s, 3, "DurationFormat", "7");
    push(
        &mut s,
        3,
        "Start",
        &format!(
            "{}T08:00:00",
            res.project_start.unwrap_or(project.start_date).to_iso()
        ),
    );
    push(&mut s, 3, "Finish", &finish);
    push(&mut s, 3, "PercentComplete", "0");
    s.push_str("    </Task>\n");

    for (i, task) in project.tasks.iter().enumerate() {
        let sch = res.task(&task.id);
        let (start_date, finish_date, duration, percent) = match sch {
            Some(t) => (
                t.start_date,
                t.finish_date,
                t.duration,
                t.percent_complete,
            ),
            None => (project.start_date, project.start_date, 0, 0.0),
        };
        let is_summary = task.kind == TaskKind::Summary;
        let is_milestone = task.kind == TaskKind::Milestone && duration == 0;

        s.push_str("    <Task>\n");
        push(&mut s, 3, "UID", &(i + 1).to_string());
        push(&mut s, 3, "ID", &(i + 1).to_string());
        push(&mut s, 3, "Name", &task.name);
        push(&mut s, 3, "Type", "0");
        push(&mut s, 3, "IsNull", "0");
        push(&mut s, 3, "OutlineLevel", &(task.level + 1).to_string());
        push(&mut s, 3, "Summary", if is_summary { "1" } else { "0" });
        push(&mut s, 3, "Milestone", if is_milestone { "1" } else { "0" });
        push(&mut s, 3, "Duration", &format!("PT{}M", duration * mpd));
        push(&mut s, 3, "DurationFormat", "7");
        push(&mut s, 3, "Start", &format!("{}T08:00:00", start_date.to_iso()));
        push(
            &mut s,
            3,
            "Finish",
            &format!("{}T17:00:00", finish_date.to_iso()),
        );
        push(
            &mut s,
            3,
            "PercentComplete",
            &(percent.round().clamp(0.0, 100.0) as i64).to_string(),
        );
        if !task.note.is_empty() {
            push(&mut s, 3, "Notes", &task.note);
        }
        if let (Some(ct), Some(cd)) = (task.constraint_type, task.constraint_date) {
            push(&mut s, 3, "ConstraintType", &ct.to_mspdi().to_string());
            push(
                &mut s,
                3,
                "ConstraintDate",
                &format!("{}T08:00:00", cd.to_iso()),
            );
        }

        for link in &task.links {
            let Some(pred_idx) = project.index_of(&link.from_id) else {
                continue;
            };
            s.push_str("      <PredecessorLink>\n");
            push(&mut s, 4, "PredecessorUID", &(pred_idx + 1).to_string());
            push(&mut s, 4, "Type", &link.link_type.to_mspdi().to_string());
            push(&mut s, 4, "CrossProject", "0");
            push(
                &mut s,
                4,
                "LinkLag",
                &lag_days_to_tenths(link.lag, mpd).to_string(),
            );
            push(&mut s, 4, "LagFormat", "7");
            s.push_str("      </PredecessorLink>\n");
        }

        s.push_str("    </Task>\n");
    }
    s.push_str("  </Tasks>\n");

    // Resources (name only, assignments are intentionally not emitted).
    if !project.resources.is_empty() {
        s.push_str("  <Resources>\n");
        for (i, r) in project.resources.iter().enumerate() {
            s.push_str("    <Resource>\n");
            push(&mut s, 3, "UID", &(i + 1).to_string());
            push(&mut s, 3, "ID", &(i + 1).to_string());
            push(&mut s, 3, "Name", &r.name);
            push(&mut s, 3, "Type", "1");
            s.push_str("    </Resource>\n");
        }
        s.push_str("  </Resources>\n");
    }

    s.push_str("</Project>\n");
    s
}

fn push(out: &mut String, indent: usize, name: &str, value: &str) {
    out.push_str(&"  ".repeat(indent));
    out.push('<');
    out.push_str(name);
    out.push('>');
    out.push_str(&xml::escape_text(value));
    out.push_str("</");
    out.push_str(name);
    out.push_str(">\n");
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "project".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpp_core::Link;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Project xmlns="http://schemas.microsoft.com/project">
  <SaveVersion>14</SaveVersion>
  <Name>Demo HVAC</Name>
  <Company>Nha thau</Company>
  <StartDate>2026-12-01T08:00:00</StartDate>
  <FinishDate>2026-12-07T17:00:00</FinishDate>
  <MinutesPerDay>480</MinutesPerDay>
  <CalendarUID>1</CalendarUID>
  <Calendars><Calendar><UID>1</UID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar>
    <WeekDays>
      <WeekDay><DayType>1</DayType><DayWorking>0</DayWorking></WeekDay>
      <WeekDay><DayType>2</DayType><DayWorking>1</DayWorking></WeekDay>
      <WeekDay><DayType>3</DayType><DayWorking>1</DayWorking></WeekDay>
      <WeekDay><DayType>4</DayType><DayWorking>1</DayWorking></WeekDay>
      <WeekDay><DayType>5</DayType><DayWorking>1</DayWorking></WeekDay>
      <WeekDay><DayType>6</DayType><DayWorking>1</DayWorking></WeekDay>
      <WeekDay><DayType>7</DayType><DayWorking>1</DayWorking></WeekDay>
    </WeekDays>
    <Exceptions><Exception><TimePeriod><FromDate>2026-12-02T00:00:00</FromDate><ToDate>2026-12-02T23:59:59</ToDate></TimePeriod><DayWorking>0</DayWorking></Exception></Exceptions>
  </Calendar></Calendars>
  <Tasks>
    <Task><UID>0</UID><ID>0</ID><Name>Demo HVAC</Name><Summary>1</Summary><OutlineLevel>0</OutlineLevel></Task>
    <Task><UID>1</UID><ID>1</ID><Name>Hệ thống HVAC</Name><OutlineLevel>1</OutlineLevel><Summary>1</Summary><Duration>PT0H0M0S</Duration></Task>
    <Task><UID>2</UID><ID>2</ID><Name>Shop drawing</Name><OutlineLevel>2</OutlineLevel><Summary>0</Summary><Milestone>0</Milestone><Duration>PT16H0M0S</Duration><PercentComplete>100</PercentComplete></Task>
    <Task><UID>3</UID><ID>3</ID><Name>Lắp ống gió</Name><OutlineLevel>2</OutlineLevel><Summary>0</Summary><Milestone>0</Milestone><Duration>PT24H0M0S</Duration><PercentComplete>25</PercentComplete>
      <PredecessorLink><PredecessorUID>2</PredecessorUID><Type>1</Type><LinkLag>0</LinkLag><LagFormat>7</LagFormat></PredecessorLink>
    </Task>
    <Task><UID>4</UID><ID>4</ID><Name>Bàn giao</Name><OutlineLevel>2</OutlineLevel><Summary>0</Summary><Milestone>1</Milestone><Duration>PT0H0M0S</Duration>
      <PredecessorLink><PredecessorUID>3</PredecessorUID><Type>1</Type><LinkLag>0</LinkLag></PredecessorLink>
    </Task>
  </Tasks>
</Project>"#;

    #[test]
    fn imports_sample() {
        let (p, rep) = import(SAMPLE).unwrap();
        assert_eq!(p.name, "Demo HVAC");
        assert_eq!(p.tasks.len(), 4);
        assert_eq!(rep.link_count, 2);
        assert_eq!(p.calendar.working_weekdays(), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(p.tasks[1].duration_days, 2); // PT16H with 480 min/day
        assert_eq!(p.tasks[2].duration_days, 3); // PT24H
        assert_eq!(p.tasks[3].kind, TaskKind::Milestone);
        assert!(p.calendar.holidays.contains(&Date::new(2026, 12, 2)));
    }

    #[test]
    fn roundtrip_export_import() {
        let (p, _) = import(SAMPLE).unwrap();
        let xml = export(&p);
        let (p2, _) = import(&xml).unwrap();
        assert_eq!(p.tasks.len(), p2.tasks.len());
        assert_eq!(p.calendar.working_weekdays(), p2.calendar.working_weekdays());
        assert_eq!(p2.tasks[2].links.len(), 1);
        assert_eq!(p2.tasks[2].links[0].link_type, LinkType::FS);
    }

    #[test]
    fn export_contains_computed_dates() {
        let (p, _) = import(SAMPLE).unwrap();
        let xml = export(&p);
        let res = schedule(&p);
        assert!(res.is_ok());
        assert!(xml.contains("2026-12-01T08:00:00"));
        assert!(xml.contains("<Summary>1</Summary>"));
    }

    #[test]
    fn duration_parsing() {
        assert_eq!(parse_duration_days("PT16H0M0S", 480), 2);
        assert_eq!(parse_duration_days("PT8H0M0S", 480), 1);
        assert_eq!(parse_duration_days("PT4H0M0S", 480), 1); // rounds up
        assert_eq!(parse_duration_days("PT0H0M0S", 480), 0);
        assert_eq!(parse_duration_days("PT1H30M0S", 480), 1);
    }

    #[test]
    fn lag_conversion() {
        assert_eq!(lag_tenths_to_days(4800.0, 480), 1);
        assert_eq!(lag_tenths_to_days(2400.0, 480), 1); // 4h -> 1 day (ceil)
        assert_eq!(lag_tenths_to_days(-4800.0, 480), -1);
        assert_eq!(lag_days_to_tenths(2, 480), 9600);
    }

    #[test]
    fn manual_project_exports() {
        let mut p = Project::new("p1", "Manual", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![]);
        let mut a = Task::new("a", "A", 3);
        a.links.push(Link::new("b", LinkType::FS, 0));
        let b = Task::new("b", "B", 2);
        p.tasks = vec![a, b];
        let xml = export(&p);
        assert!(xml.contains("<Name>A</Name>"));
    }
}
