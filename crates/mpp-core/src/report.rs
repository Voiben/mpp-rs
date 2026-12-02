//! Plain text reporting helpers (terminal friendly, ASCII borders).

use crate::cpm::ScheduleResult;
use crate::model::{Project, TaskKind};
use crate::validate::{Severity, ValidationReport};

/// Hierarchical WBS numbering derived from outline levels: 1, 1.1, 1.2, 2 ...
pub fn wbs_numbers(project: &Project) -> Vec<String> {
    let mut counters: Vec<u32> = Vec::new();
    let mut out = Vec::with_capacity(project.tasks.len());
    for t in &project.tasks {
        let lvl = t.level as usize;
        if counters.len() <= lvl {
            counters.resize(lvl + 1, 0);
        }
        counters[lvl] += 1;
        counters.truncate(lvl + 1);
        out.push(
            counters
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("."),
        );
    }
    out
}

fn pad(s: &str, width: usize) -> String {
    let mut out = String::with_capacity(width);
    let mut len = 0usize;
    for ch in s.chars() {
        if len >= width {
            break;
        }
        out.push(ch);
        len += 1;
    }
    while len < width {
        out.push(' ');
        len += 1;
    }
    out
}

pub fn render_schedule(project: &Project, res: &ScheduleResult) -> String {
    let wbs = wbs_numbers(project);
    let mut s = String::new();

    s.push_str(&format!(
        "Dự án: {}\nBắt đầu: {}   Kết thúc: {}   Tổng thời gian: {} ngày làm việc\n\n",
        project.name,
        res.project_start
            .map(|d| d.to_iso())
            .unwrap_or_else(|| "-".into()),
        res.project_finish
            .map(|d| d.to_iso())
            .unwrap_or_else(|| "-".into()),
        res.project_duration
    ));

    s.push_str(&format!(
        "{} {} {} {} {} {} {} {}\n",
        pad("ID", 6),
        pad("WBS", 8),
        pad("Tên công việc", 40),
        pad("Dur", 5),
        pad("Bắt đầu", 12),
        pad("Kết thúc", 12),
        pad("Float", 6),
        "Găng"
    ));
    s.push_str(&format!("{}\n", "-".repeat(102)));

    for (i, t) in res.tasks.iter().enumerate() {
        let indent = "  ".repeat(t.level as usize);
        let name = format!("{indent}{}", t.name);
        let marker = if t.kind == TaskKind::Summary {
            ""
        } else if t.kind == TaskKind::Milestone {
            "◆"
        } else if t.critical {
            "*"
        } else {
            ""
        };
        s.push_str(&format!(
            "{} {} {} {} {} {} {} {}\n",
            pad(&t.id, 6),
            pad(wbs.get(i).map(|x| x.as_str()).unwrap_or(""), 8),
            pad(&name, 40),
            pad(&t.duration.to_string(), 5),
            pad(&t.start_date.to_iso(), 12),
            pad(&t.finish_date.to_iso(), 12),
            pad(&t.total_float.to_string(), 6),
            marker
        ));
    }

    s.push_str(&format!("\nĐường găng ({} công việc): ", res.critical_path.len()));
    let names: Vec<String> = res
        .critical_path
        .iter()
        .filter_map(|id| res.task(id).map(|t| t.name.clone()))
        .collect();
    s.push_str(&names.join(" → "));
    s.push('\n');

    if !res.warnings.is_empty() {
        s.push_str(&format!("\nCảnh báo ({}):\n", res.warnings.len()));
        for w in &res.warnings {
            s.push_str(&format!("  ! {w}\n"));
        }
    }
    s
}

pub fn render_validation(rep: &ValidationReport) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Kiểm tra: {} lỗi, {} cảnh báo\n",
        rep.error_count(),
        rep.warning_count()
    ));
    for issue in &rep.issues {
        let tag = match issue.severity {
            Severity::Error => "LỖI ",
            Severity::Warning => "CẢNH",
            Severity::Info => "INFO",
        };
        let tid = issue.task_id.as_deref().unwrap_or("-");
        s.push_str(&format!(
            "  [{tag}] ({}) {}: {}\n",
            issue.code, tid, issue.message
        ));
    }
    s
}
