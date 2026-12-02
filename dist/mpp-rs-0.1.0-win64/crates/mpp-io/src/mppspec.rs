//! Build a `pymppwriter` project spec (JSON) from the Rust model.
//!
//! `pymppwriter` writes native MPP14 by patching a template `.mpp` produced by a
//! licensed Microsoft Project. It consumes a simple JSON description; this module
//! is the single place where our model is translated into that description so the
//! Rust engine stays the source of truth for dates, floats and the critical path.

use mpp_core::{
    report::wbs_numbers, schedule, ConstraintType, Date, Project, TaskKind,
};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const WORK_START: &str = "08:00";
const WORK_FINISH: &str = "17:00";

fn day_name(idx: usize) -> &'static str {
    // 0 = Sunday ... 6 = Saturday (our convention) -> pymppwriter names.
    match idx {
        0 => "sun",
        1 => "mon",
        2 => "tue",
        3 => "wed",
        4 => "thu",
        5 => "fri",
        _ => "sat",
    }
}

fn constraint_name(c: ConstraintType) -> &'static str {
    match c {
        ConstraintType::Asap => "ASAP",
        ConstraintType::Alap => "ALAP",
        ConstraintType::Mso => "MSO",
        ConstraintType::Snet => "SNET",
        ConstraintType::Snlt => "SNLT",
        ConstraintType::Fnet => "FNET",
        ConstraintType::Fnlt => "FNLT",
    }
}

fn dt(date: Date, time: &str) -> String {
    format!("{}T{}", date.to_iso(), time)
}

/// Full project spec understood by `pymppwriter.cli.load_project`.
pub fn build_spec(project: &Project) -> Value {
    let res = schedule(project);
    let wbs = wbs_numbers(project);

    // uid = position + 1 (MS Project style).
    let uid_of: HashMap<&str, usize> = project
        .tasks
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id.as_str(), i + 1))
        .collect();

    // Parent UID from outline levels.
    let mut parent: Vec<usize> = vec![0; project.tasks.len()];
    let mut stack: Vec<(u32, usize)> = Vec::new();
    for (i, t) in project.tasks.iter().enumerate() {
        while let Some((lvl, _)) = stack.last() {
            if *lvl >= t.level {
                stack.pop();
            } else {
                break;
            }
        }
        parent[i] = stack.last().map(|(_, uid)| *uid).unwrap_or(0);
        stack.push((t.level, i + 1));
    }

    // Calendar: working week + holidays.
    let mut week = Map::new();
    for (idx, working) in project.calendar.work_days.iter().enumerate() {
        let value = if *working {
            json!([["08:00", "12:00"], ["13:00", "17:00"]])
        } else {
            Value::Null
        };
        week.insert(day_name(idx).to_string(), value);
    }

    let holidays: Vec<String> = project
        .calendar
        .holidays
        .iter()
        .map(|d| d.to_iso())
        .collect();

    // Tasks.
    let mut tasks: Vec<Value> = Vec::with_capacity(project.tasks.len());
    for (i, t) in project.tasks.iter().enumerate() {
        let sch = res.task(&t.id);
        let (start_date, finish_date, duration) = match sch {
            Some(s) => (s.start_date, s.finish_date, s.duration as f64),
            None => (project.start_date, project.start_date, t.duration_days as f64),
        };

        let mut obj = Map::new();
        obj.insert("uid".into(), json!(i + 1));
        obj.insert("name".into(), json!(t.name));
        obj.insert("start".into(), json!(dt(start_date, WORK_START)));
        obj.insert("finish".into(), json!(dt(finish_date, WORK_FINISH)));
        obj.insert("duration_days".into(), json!(duration));
        obj.insert("outline_level".into(), json!(t.level + 1));
        obj.insert("parent_uid".into(), json!(parent[i]));
        obj.insert("duration_units".into(), json!("d"));
        obj.insert("task_type".into(), json!("fixed_duration"));
        obj.insert(
            "estimated".into(),
            json!(matches!(t.kind, TaskKind::Milestone) && duration > 0.0),
        );
        if !t.note.is_empty() {
            obj.insert("notes".into(), json!(t.note));
        }
        if let Some(w) = wbs.get(i) {
            obj.insert("wbs".into(), json!(w));
        }
        if t.percent_complete > 0.0 {
            obj.insert(
                "percent_complete".into(),
                json!(t.percent_complete.round().clamp(0.0, 100.0) as i64),
            );
        }
        if let Some(ct) = t.constraint_type {
            obj.insert("constraint".into(), json!(constraint_name(ct)));
            if let Some(cd) = t.constraint_date {
                obj.insert("constraint_date".into(), json!(dt(cd, WORK_START)));
            }
        }
        tasks.push(Value::Object(obj));
    }

    // Links.
    let mut links: Vec<Value> = Vec::new();
    for (i, t) in project.tasks.iter().enumerate() {
        for l in &t.links {
            let Some(pred) = uid_of.get(l.from_id.as_str()) else {
                continue;
            };
            links.push(json!({
                "pred": *pred,
                "succ": i + 1,
                "type": l.link_type.as_str(),
                "lag_days": l.lag as f64,
            }));
        }
    }

    // Resources and assignments.
    let mut resource_uid: HashMap<&str, usize> = HashMap::new();
    let mut resources: Vec<Value> = Vec::new();
    for (i, r) in project.resources.iter().enumerate() {
        resource_uid.insert(r.id.as_str(), i + 1);
        resources.push(json!({
            "uid": i + 1,
            "name": r.name,
            "initials": r.id,
            "max_units": if r.capacity > 0.0 { r.capacity } else { 1.0 },
        }));
    }
    let mut assignments: Vec<Value> = Vec::new();
    for (i, t) in project.tasks.iter().enumerate() {
        for rid in &t.resources {
            if let Some(ruid) = resource_uid.get(rid.as_str()) {
                assignments.push(json!({ "task": i + 1, "resource": *ruid, "units": 1.0 }));
            }
        }
    }

    let mut spec = Map::new();
    spec.insert("title".into(), json!(project.name));
    spec.insert("start".into(), json!(dt(project.start_date, WORK_START)));
    spec.insert(
        "calendar".into(),
        json!({
            "name": "Standard",
            "week": Value::Object(week),
            "holidays": holidays,
        }),
    );
    spec.insert("tasks".into(), Value::Array(tasks));
    spec.insert("links".into(), Value::Array(links));
    if !resources.is_empty() {
        spec.insert("resources".into(), Value::Array(resources));
        spec.insert("assignments".into(), Value::Array(assignments));
    }
    if !project.company.is_empty() {
        spec.insert("company".into(), json!(project.company));
    }
    if let Some(report_date) = project.report_date {
        spec.insert("status_date".into(), json!(dt(report_date, WORK_START)));
    }

    Value::Object(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpp_core::{Link, LinkType, Task, WorkCalendar};

    fn demo() -> Project {
        let mut p = Project::new("p", "Demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5, 6], vec![Date::new(2027, 1, 1)]);
        let mut parent = Task::new("s", "Giai doan", 0);
        parent.kind = TaskKind::Summary;
        let mut a = Task::new("a", "Viec A", 2);
        a.level = 1;
        let mut b = Task::new("b", "Viec B", 1);
        b.level = 1;
        b.links.push(Link::new("a", LinkType::FS, 0));
        p.tasks = vec![parent, a, b];
        p.normalise();
        p
    }

    #[test]
    fn spec_has_hierarchy_and_links() {
        let p = demo();
        let spec = build_spec(&p);
        let tasks = spec["tasks"].as_array().unwrap();
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[1]["uid"], 2);
        assert_eq!(tasks[1]["outline_level"], 2);
        assert_eq!(tasks[1]["parent_uid"], 1);
        assert_eq!(tasks[2]["start"], "2026-12-03T08:00");
        let links = spec["links"].as_array().unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["pred"], 2);
        assert_eq!(links[0]["succ"], 3);
        assert_eq!(spec["calendar"]["holidays"][0], "2027-01-01");
        assert!(spec["calendar"]["week"]["sun"].is_null());
        assert!(spec["calendar"]["week"]["sat"].is_array());
    }

    #[test]
    fn summary_duration_rolls_up() {
        let p = demo();
        let spec = build_spec(&p);
        let tasks = spec["tasks"].as_array().unwrap();
        assert_eq!(tasks[0]["duration_days"], 3.0);
    }
}
