//! Critical Path Method engine.
//!
//! The engine works on integer *working day indices* (index 0 = first working
//! day on/after the project start) exactly like the reference web tool, then maps
//! indices back to calendar dates. This keeps day based durations stable across
//! holidays and non working week days.
//!
//! Supported relations: FS, SS, FF, SF with lag (working days).
//! Supported constraints: ASAP, ALAP, SNET, SNLT, FNET, FNLT, MSO.

use crate::date::Date;
use crate::model::{ConstraintType, LinkType, Project, TaskKind};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSchedule {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub kind: TaskKind,
    pub duration: i64,
    /// Early start, working day index.
    pub start: i64,
    /// Exclusive finish, working day index (`start + duration`).
    pub finish: i64,
    pub early_start: i64,
    pub early_finish: i64,
    pub late_start: i64,
    pub late_finish: i64,
    pub total_float: i64,
    pub free_float: i64,
    pub critical: bool,
    pub start_date: Date,
    pub finish_date: Date,
    pub percent_complete: f64,
}

impl TaskSchedule {
    /// Inclusive index of the last working day of the task.
    pub fn finish_inclusive(&self) -> i64 {
        if self.duration > 0 {
            self.finish - 1
        } else {
            self.start
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScheduleResult {
    pub tasks: Vec<TaskSchedule>,
    pub project_duration: i64,
    pub project_start: Option<Date>,
    pub project_finish: Option<Date>,
    pub critical_path: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub has_cycle: bool,
    pub cycle_nodes: Vec<String>,
}

impl ScheduleResult {
    pub fn task(&self, id: &str) -> Option<&TaskSchedule> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn is_ok(&self) -> bool {
        self.errors.is_empty() && !self.has_cycle
    }
}

fn task_duration(task: &crate::model::Task) -> i64 {
    if task.kind == TaskKind::Milestone {
        0
    } else {
        task.duration_days.max(0)
    }
}

pub fn schedule(project: &Project) -> ScheduleResult {
    let mut res = ScheduleResult::default();
    let cal = &project.calendar;

    if !cal.has_any_working_day() {
        res.errors
            .push("Lịch không có ngày làm việc nào (workDays rỗng).".to_string());
        return res;
    }
    let n = project.tasks.len();
    if n == 0 {
        res.project_start = Some(cal.next_working(project.start_date));
        res.project_finish = Some(cal.next_working(project.start_date));
        return res;
    }

    let flags = project.summary_flags();
    let id_index: HashMap<&str, usize> = project
        .tasks
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id.as_str(), i))
        .collect();

    // Duplicate ids make links ambiguous.
    if id_index.len() != n {
        let mut seen = std::collections::HashSet::new();
        for t in &project.tasks {
            if !seen.insert(t.id.as_str()) {
                res.errors.push(format!("Trùng ID công việc: {}", t.id));
            }
        }
    }

    let leaves: Vec<usize> = (0..n).filter(|i| !flags[*i]).collect();
    if leaves.is_empty() {
        res.errors
            .push("Không có công việc lá nào để lập tiến độ.".to_string());
        return res;
    }

    let mut preds: Vec<Vec<(usize, LinkType, i64)>> = vec![Vec::new(); n];
    let mut succs: Vec<Vec<(usize, LinkType, i64)>> = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];

    for &i in &leaves {
        let task = &project.tasks[i];
        if task.duration_days < 0 {
            res.warnings.push(format!(
                "Công việc \"{}\" có thời lượng âm ({}), đã coi là 0.",
                task.name, task.duration_days
            ));
        }
        for link in &task.links {
            let Some(&j) = id_index.get(link.from_id.as_str()) else {
                res.warnings.push(format!(
                    "Công việc \"{}\" tham chiếu tiền nhiệm không tồn tại: {}",
                    task.name, link.from_id
                ));
                continue;
            };
            if flags[j] {
                res.warnings.push(format!(
                    "Công việc \"{}\" liên kết tới dòng tổng \"{}\" — bỏ qua (chỉ hỗ trợ liên kết giữa công việc lá).",
                    task.name, project.tasks[j].name
                ));
                continue;
            }
            if j == i {
                res.warnings.push(format!(
                    "Công việc \"{}\" tự liên kết chính nó — bỏ qua.",
                    task.name
                ));
                continue;
            }
            preds[i].push((j, link.link_type, link.lag));
            succs[j].push((i, link.link_type, link.lag));
            indeg[i] += 1;
        }
    }

    // Kahn topological sort over leaves only.
    let mut deg = indeg.clone();
    let mut queue: VecDeque<usize> = leaves
        .iter()
        .copied()
        .filter(|i| deg[*i] == 0)
        .collect();
    let mut order: Vec<usize> = Vec::with_capacity(leaves.len());
    while let Some(u) = queue.pop_front() {
        order.push(u);
        for (v, _, _) in &succs[u] {
            if deg[*v] > 0 {
                deg[*v] -= 1;
                if deg[*v] == 0 {
                    queue.push_back(*v);
                }
            }
        }
    }

    if order.len() < leaves.len() {
        res.has_cycle = true;
        let mut cyc: Vec<String> = leaves
            .iter()
            .filter(|i| deg[**i] > 0)
            .map(|i| project.tasks[*i].name.clone())
            .collect();
        cyc.dedup();
        res.cycle_nodes = cyc.clone();
        res.errors.push(format!(
            "Phát hiện vòng lặp liên kết giữa các công việc: {}",
            cyc.join(" → ")
        ));
        return res;
    }

    let dur: Vec<i64> = (0..n).map(|i| task_duration(&project.tasks[i])).collect();

    // ---- Forward pass -------------------------------------------------
    let mut start = vec![0i64; n];
    let mut finish = vec![0i64; n];

    for &i in &order {
        let d = dur[i];
        let task = &project.tasks[i];
        let mut es = 0i64;

        for (p, lt, lag) in &preds[i] {
            let sp = start[*p];
            let fp = finish[*p];
            let cand = match lt {
                LinkType::FS => fp + lag,
                LinkType::SS => sp + lag,
                LinkType::FF => fp + lag - d,
                LinkType::SF => sp + lag - d,
            };
            if cand > es {
                es = cand;
            }
        }

        if let (Some(ct), Some(cd)) = (task.constraint_type, task.constraint_date) {
            let idx = cal.index_of_date(project.start_date, cd);
            match ct {
                ConstraintType::Snet => es = es.max(idx),
                ConstraintType::Mso => {
                    if es > idx {
                        res.warnings.push(format!(
                            "Công việc \"{}\": ràng buộc Must Start On {} bị tiền nhiệm đẩy trễ {} ngày làm việc.",
                            task.name,
                            cd.to_iso(),
                            es - idx
                        ));
                    } else {
                        es = idx;
                    }
                }
                ConstraintType::Fnet => es = es.max(idx + 1 - d),
                ConstraintType::Fnlt | ConstraintType::Snlt | ConstraintType::Alap => {}
                ConstraintType::Asap => {}
            }
        }

        start[i] = es.max(0);
        finish[i] = start[i] + d;
    }

    let project_end = order.iter().map(|i| finish[*i]).max().unwrap_or(0);

    // A zero-duration milestone still occupies its start day, so the inclusive
    // end of the project is at least `start + 1`. Keeping this separate from
    // `project_end` (used by the backward pass) preserves zero float on a
    // terminal milestone.
    let project_end_inclusive = order
        .iter()
        .map(|i| finish[*i].max(start[*i] + 1))
        .max()
        .unwrap_or(1);

    // ---- Backward pass ------------------------------------------------
    let mut lf = vec![project_end; n];
    let mut ls = vec![0i64; n];

    for &i in order.iter().rev() {
        let d = dur[i];
        let task = &project.tasks[i];
        let mut l = project_end;

        for (s, lt, lag) in &succs[i] {
            let cand = match lt {
                LinkType::FS => start[*s] - lag,
                LinkType::SS => start[*s] - lag + d,
                LinkType::FF => finish[*s] - lag,
                LinkType::SF => finish[*s] - lag + d,
            };
            if cand < l {
                l = cand;
            }
        }

        if let (Some(ct), Some(cd)) = (task.constraint_type, task.constraint_date) {
            let idx = cal.index_of_date(project.start_date, cd);
            match ct {
                ConstraintType::Fnlt => l = l.min(idx + 1),
                ConstraintType::Snlt => l = l.min(idx + d),
                _ => {}
            }
        }

        lf[i] = l.max(finish[i]);
        ls[i] = lf[i] - d;
    }

    // ALAP tasks are pushed to their late start.
    for &i in &order {
        if project.tasks[i].constraint_type == Some(ConstraintType::Alap) {
            start[i] = ls[i];
            finish[i] = lf[i];
        }
    }

    // ---- Roll up summaries --------------------------------------------
    let mut s_start = vec![0i64; n];
    let mut s_finish = vec![0i64; n];
    for i in (0..n).rev() {
        if flags[i] {
            let lvl = project.tasks[i].level;
            let mut mn = i64::MAX;
            let mut mx = i64::MIN;
            let mut j = i + 1;
            while j < n && project.tasks[j].level > lvl {
                mn = mn.min(s_start[j]);
                mx = mx.max(s_finish[j]);
                j += 1;
            }
            if mn == i64::MAX {
                s_start[i] = 0;
                s_finish[i] = 0;
            } else {
                s_start[i] = mn;
                s_finish[i] = mx;
            }
        } else {
            s_start[i] = start[i];
            // Include the milestone day in the summary span as well.
            s_finish[i] = finish[i].max(start[i] + 1);
        }
    }

    // ---- Emit ----------------------------------------------------------
    let mut out: Vec<TaskSchedule> = Vec::with_capacity(n);
    for i in 0..n {
        let task = &project.tasks[i];
        let is_summary = flags[i];
        let d = if is_summary {
            s_finish[i] - s_start[i]
        } else {
            dur[i]
        };

        let start_date = cal.date_of_index(project.start_date, s_start[i]);
        let finish_date = if d > 0 {
            cal.date_of_index(project.start_date, s_finish[i] - 1)
        } else {
            start_date
        };

        let total_float = if is_summary { 0 } else { ls[i] - start[i] };

        let free_float = if is_summary {
            0
        } else if succs[i].is_empty() {
            project_end - finish[i]
        } else {
            let mut ff = i64::MAX;
            for (s, lt, lag) in &succs[i] {
                let required = match lt {
                    LinkType::FS => finish[i] + lag,
                    LinkType::SS => start[i] + lag,
                    LinkType::FF => finish[i] + lag - dur[*s],
                    LinkType::SF => start[i] + lag - dur[*s],
                };
                ff = ff.min(start[*s] - required);
            }
            if ff == i64::MAX {
                0
            } else {
                ff.max(0)
            }
        };

        let kind = if is_summary {
            TaskKind::Summary
        } else if d == 0 {
            TaskKind::Milestone
        } else {
            TaskKind::Task
        };

        out.push(TaskSchedule {
            id: task.id.clone(),
            name: task.name.clone(),
            level: task.level,
            kind,
            duration: d,
            start: s_start[i],
            finish: s_finish[i],
            early_start: start[i],
            early_finish: finish[i],
            late_start: ls[i],
            late_finish: lf[i],
            total_float,
            free_float,
            critical: !is_summary && total_float <= 0,
            start_date,
            finish_date,
            percent_complete: task.percent_complete,
        });
    }

    let mut critical: Vec<String> = out
        .iter()
        .filter(|t| t.critical)
        .map(|t| t.id.clone())
        .collect();
    critical.sort_by_key(|id| {
        out.iter()
            .find(|t| &t.id == id)
            .map(|t| (t.start, t.id.clone()))
            .unwrap_or((0, id.clone()))
    });

    res.project_duration = s_finish
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(project_end_inclusive);
    res.project_start = Some(cal.date_of_index(project.start_date, 0));
    res.project_finish = Some(cal.date_of_index(
        project.start_date,
        res.project_duration.saturating_sub(1),
    ));
    res.critical_path = critical;
    res.tasks = out;
    res
}

/// Convenience: end date of the project for a calendar/project pair.
pub fn project_finish(project: &Project) -> Option<Date> {
    schedule(project).project_finish
}

/// Working-day distance helper used by reports.
pub fn float_label(days: i64) -> String {
    if days == 0 {
        "0 (găng)".to_string()
    } else {
        format!("{days}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::WorkCalendar;
    use crate::model::{Link, Project, Task};

    fn demo_project() -> Project {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5, 6], vec![]);
        p.tasks = vec![
            Task::new("a", "A", 2),
            Task::new("b", "B", 3).with_link("a", LinkType::FS, 0),
            Task::new("c", "C", 1).with_link("b", LinkType::FS, 0),
        ];
        p
    }

    #[test]
    fn sequential_fs_chain() {
        let p = demo_project();
        let r = schedule(&p);
        assert!(r.is_ok(), "{:?}", r.errors);
        assert_eq!(r.task("a").unwrap().start, 0);
        assert_eq!(r.task("a").unwrap().finish, 2);
        assert_eq!(r.task("b").unwrap().start, 2);
        assert_eq!(r.task("c").unwrap().start, 5);
        assert_eq!(r.project_duration, 6);
        // A and C are on the critical path, B too (pure chain).
        assert_eq!(r.critical_path.len(), 3);
    }

    #[test]
    fn parallel_branch_float() {
        let mut p = demo_project();
        p.tasks.push(Task::new("x", "X", 1)); // independent, no links
        let r = schedule(&p);
        let x = r.task("x").unwrap();
        assert_eq!(x.total_float, 5);
        assert!(!x.critical);
    }

    #[test]
    fn lag_and_ss() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![]);
        p.tasks = vec![
            Task::new("a", "A", 5),
            Task::new("b", "B", 2).with_link("a", LinkType::SS, 2),
        ];
        let r = schedule(&p);
        assert_eq!(r.task("b").unwrap().start, 2);
    }

    #[test]
    fn cycle_is_detected() {
        let mut p = demo_project();
        p.tasks[0].links.push(Link::new("c", LinkType::FS, 0));
        let r = schedule(&p);
        assert!(r.has_cycle);
        assert!(!r.errors.is_empty());
    }

    #[test]
    fn milestone_at_end_extends_project_by_its_day() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![]);
        p.tasks = vec![
            Task::new("a", "A", 2),
            Task::milestone("m", "M").with_link("a", LinkType::FS, 0),
        ];
        let r = schedule(&p);
        // 2026-12-01 (Tue) + 2 working days -> A ends 12-02, milestone on 12-03.
        assert_eq!(r.task("m").unwrap().start_date, Date::new(2026, 12, 3));
        assert_eq!(r.project_finish, Some(Date::new(2026, 12, 3)));
        assert_eq!(r.project_duration, 3);
        assert_eq!(r.task("m").unwrap().total_float, 0);
        assert!(r.task("m").unwrap().critical);
    }

    #[test]
    fn summary_ending_with_milestone_includes_that_day() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![]);
        let mut parent = Task::new("s", "Summary", 0);
        parent.kind = TaskKind::Summary;
        let mut child = Task::new("c", "C", 2);
        child.level = 1;
        let mut m = Task::milestone("m", "M");
        m.level = 1;
        m.links.push(Link::new("c", LinkType::FS, 0));
        p.tasks = vec![parent, child, m];
        let r = schedule(&p);
        let s = r.task("s").unwrap();
        assert_eq!(s.start_date, Date::new(2026, 12, 1));
        assert_eq!(s.finish_date, Date::new(2026, 12, 3));
        assert_eq!(s.duration, 3);
    }

    #[test]
    fn summary_spans_children() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.calendar = WorkCalendar::from_weekdays(&[1, 2, 3, 4, 5], vec![]);
        let mut parent = Task::new("s", "Summary", 0);
        parent.kind = TaskKind::Summary;
        let mut c1 = Task::new("c1", "C1", 2);
        c1.level = 1;
        let mut c2 = Task::new("c2", "C2", 3);
        c2.level = 1;
        c2.links.push(Link::new("c1", LinkType::FS, 0));
        p.tasks = vec![parent, c1, c2];
        let r = schedule(&p);
        let s = r.task("s").unwrap();
        assert_eq!(s.start, 0);
        assert_eq!(s.finish, 5);
        assert_eq!(s.duration, 5);
    }
}
