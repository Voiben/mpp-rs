//! Data validation: structural checks that must pass before a schedule is
//! trusted or exported.

use crate::cpm::{schedule, ScheduleResult};
use crate::model::{Project, TaskKind};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub severity: Severity,
    pub code: &'static str,
    pub task_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    pub issues: Vec<Issue>,
}

impl ValidationReport {
    pub fn errors(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|i| i.severity == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Issue> {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
    }

    pub fn error_count(&self) -> usize {
        self.errors().count()
    }

    pub fn warning_count(&self) -> usize {
        self.warnings().count()
    }

    pub fn is_valid(&self) -> bool {
        self.error_count() == 0
    }

    fn push(&mut self, severity: Severity, code: &'static str, task_id: Option<&str>, msg: String) {
        self.issues.push(Issue {
            severity,
            code,
            task_id: task_id.map(|s| s.to_string()),
            message: msg,
        });
    }

    pub fn error(&mut self, code: &'static str, task_id: Option<&str>, msg: String) {
        self.push(Severity::Error, code, task_id, msg);
    }

    pub fn warn(&mut self, code: &'static str, task_id: Option<&str>, msg: String) {
        self.push(Severity::Warning, code, task_id, msg);
    }

    pub fn info(&mut self, code: &'static str, task_id: Option<&str>, msg: String) {
        self.push(Severity::Info, code, task_id, msg);
    }
}

pub fn validate(project: &Project) -> ValidationReport {
    let mut rep = ValidationReport::default();

    if project.name.trim().is_empty() {
        rep.warn("project-name", None, "Dự án chưa có tên.".into());
    }
    if !project.start_date.is_valid() {
        rep.error(
            "start-date",
            None,
            format!("Ngày bắt đầu không hợp lệ: {}", project.start_date),
        );
    }
    if !project.calendar.has_any_working_day() {
        rep.error(
            "calendar-empty",
            None,
            "Lịch không có ngày làm việc nào (workDays rỗng).".into(),
        );
    }

    // IDs
    let mut seen: HashSet<&str> = HashSet::new();
    for t in &project.tasks {
        if t.id.trim().is_empty() {
            rep.error("task-id-empty", None, "Có công việc không có ID.".into());
        }
        if !seen.insert(t.id.as_str()) {
            rep.error(
                "task-id-dup",
                Some(&t.id),
                format!("Trùng ID công việc: {}", t.id),
            );
        }
        if t.name.trim().is_empty() {
            rep.warn(
                "task-name-empty",
                Some(&t.id),
                format!("Công việc {} chưa có tên.", t.id),
            );
        }
        if t.duration_days < 0 {
            rep.error(
                "duration-negative",
                Some(&t.id),
                format!("Thời lượng âm: {} ngày.", t.duration_days),
            );
        }
        if !(0.0..=100.0).contains(&t.percent_complete) {
            rep.warn(
                "percent-range",
                Some(&t.id),
                format!("% hoàn thành ngoài 0..100: {}", t.percent_complete),
            );
        }
        if t.kind == TaskKind::Milestone && t.duration_days != 0 {
            rep.warn(
                "milestone-duration",
                Some(&t.id),
                "Mốc (milestone) nên có thời lượng 0 ngày.".into(),
            );
        }
        if t.constraint_date.is_some() && t.constraint_type.is_none() {
            rep.warn(
                "constraint-date-only",
                Some(&t.id),
                "Có ngày ràng buộc nhưng thiếu loại ràng buộc.".into(),
            );
        }
    }

    // Outline level sanity
    let mut prev_level = 0u32;
    for (i, t) in project.tasks.iter().enumerate() {
        if i == 0 {
            prev_level = t.level;
            continue;
        }
        if t.level > prev_level + 1 {
            rep.warn(
                "level-jump",
                Some(&t.id),
                format!(
                    "Cấp WBS nhảy từ {} lên {} (thiếu cấp trung gian).",
                    prev_level, t.level
                ),
            );
        }
        prev_level = t.level;
    }

    // Links
    let flags = project.summary_flags();
    let index: HashSet<&str> = project.tasks.iter().map(|t| t.id.as_str()).collect();
    for (i, t) in project.tasks.iter().enumerate() {
        if flags[i] && !t.links.is_empty() {
            rep.warn(
                "summary-link",
                Some(&t.id),
                "Dòng tổng có liên kết — engine bỏ qua, hãy gắn liên kết vào công việc lá."
                    .into(),
            );
        }
        for l in &t.links {
            if !index.contains(l.from_id.as_str()) {
                rep.error(
                    "link-missing",
                    Some(&t.id),
                    format!("Tiền nhiệm không tồn tại: {}", l.from_id),
                );
            }
            if l.from_id == t.id {
                rep.error(
                    "link-self",
                    Some(&t.id),
                    "Công việc tự liên kết chính nó.".into(),
                );
            }
        }
    }

    // Scheduling level checks (cycle detection etc.)
    let sched: ScheduleResult = schedule(project);
    if sched.has_cycle {
        rep.error(
            "link-cycle",
            None,
            format!(
                "Phát hiện vòng lặp liên kết: {}",
                sched.cycle_nodes.join(" → ")
            ),
        );
    }
    for w in &sched.warnings {
        rep.warn("schedule", None, w.clone());
    }
    for e in &sched.errors {
        if !e.contains("vòng lặp") {
            rep.error("schedule", None, e.clone());
        }
    }

    if rep.issues.is_empty() {
        rep.info("ok", None, "Không phát hiện lỗi cấu trúc.".into());
    }

    rep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::model::Task;

    #[test]
    fn detects_duplicate_and_missing_link() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        p.tasks = vec![
            Task::new("a", "A", 1),
            Task::new("a", "A2", 1),
            Task::new("b", "B", 1).with_link("zz", crate::model::LinkType::FS, 0),
        ];
        let r = validate(&p);
        assert!(r.error_count() >= 2);
    }
}
