//! Project data model, compatible with the `.tiendo.json` schema v2 used by the
//! existing web tool, so projects can be exchanged in both directions.

use crate::calendar::WorkCalendar;
use crate::date::Date;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    #[default]
    Task,
    Summary,
    Milestone,
}

impl TaskKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskKind::Task => "task",
            TaskKind::Summary => "summary",
            TaskKind::Milestone => "milestone",
        }
    }
}

impl fmt::Display for TaskKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkType {
    #[serde(rename = "FS")]
    FS,
    #[serde(rename = "SS")]
    SS,
    #[serde(rename = "FF")]
    FF,
    #[serde(rename = "SF")]
    SF,
}

impl LinkType {
    pub fn as_str(&self) -> &'static str {
        match self {
            LinkType::FS => "FS",
            LinkType::SS => "SS",
            LinkType::FF => "FF",
            LinkType::SF => "SF",
        }
    }

    /// MSPDI `PredecessorLink/Type`: 0 = FF, 1 = FS, 2 = SS, 3 = SF.
    pub fn to_mspdi(&self) -> u32 {
        match self {
            LinkType::FF => 0,
            LinkType::FS => 1,
            LinkType::SS => 2,
            LinkType::SF => 3,
        }
    }

    pub fn from_mspdi(v: u32) -> Self {
        match v {
            0 => LinkType::FF,
            2 => LinkType::SS,
            3 => LinkType::SF,
            _ => LinkType::FS,
        }
    }
}

impl fmt::Display for LinkType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LinkType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_uppercase().as_str() {
            "FS" => Ok(LinkType::FS),
            "SS" => Ok(LinkType::SS),
            "FF" => Ok(LinkType::FF),
            "SF" => Ok(LinkType::SF),
            other => Err(format!("unknown link type: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConstraintType {
    /// As soon as possible (default).
    Asap,
    /// As late as possible.
    Alap,
    /// Must start on.
    Mso,
    /// Start no earlier than.
    Snet,
    /// Start no later than.
    Snlt,
    /// Finish no earlier than.
    Fnet,
    /// Finish no later than.
    Fnlt,
}

impl ConstraintType {
    /// MSPDI `ConstraintType` codes.
    pub fn to_mspdi(&self) -> u32 {
        match self {
            ConstraintType::Asap => 0,
            ConstraintType::Alap => 1,
            ConstraintType::Mso => 2,
            ConstraintType::Snet => 4,
            ConstraintType::Snlt => 5,
            ConstraintType::Fnet => 6,
            ConstraintType::Fnlt => 7,
        }
    }

    pub fn from_mspdi(v: u32) -> Option<Self> {
        Some(match v {
            0 => ConstraintType::Asap,
            1 => ConstraintType::Alap,
            2 => ConstraintType::Mso,
            // "Must finish on" has no exact equivalent; treat it as must-start-on
            // so the date is at least honoured by the engine.
            3 => ConstraintType::Mso,
            4 => ConstraintType::Snet,
            5 => ConstraintType::Snlt,
            6 => ConstraintType::Fnet,
            7 => ConstraintType::Fnlt,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub from_id: String,
    #[serde(rename = "type", default = "default_link_type")]
    pub link_type: LinkType,
    #[serde(default)]
    pub lag: i64,
}

fn default_link_type() -> LinkType {
    LinkType::FS
}

impl Link {
    pub fn new(from_id: impl Into<String>, link_type: LinkType, lag: i64) -> Self {
        Link {
            from_id: from_id.into(),
            link_type,
            lag,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub kind: TaskKind,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub duration_days: i64,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub resources: Vec<String>,
    #[serde(default)]
    pub percent_complete: f64,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraint_type: Option<ConstraintType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraint_date: Option<Date>,
}

impl Task {
    pub fn new(id: impl Into<String>, name: impl Into<String>, duration_days: i64) -> Self {
        Task {
            id: id.into(),
            level: 0,
            kind: TaskKind::Task,
            name: name.into(),
            duration_days,
            links: Vec::new(),
            resources: Vec::new(),
            percent_complete: 0.0,
            note: String::new(),
            constraint_type: None,
            constraint_date: None,
        }
    }

    pub fn milestone(id: impl Into<String>, name: impl Into<String>) -> Self {
        let mut t = Task::new(id, name, 0);
        t.kind = TaskKind::Milestone;
        t
    }

    pub fn with_link(mut self, from_id: impl Into<String>, link_type: LinkType, lag: i64) -> Self {
        self.links.push(Link::new(from_id, link_type, lag));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub cost: f64,
    #[serde(default = "default_capacity")]
    pub capacity: f64,
}

fn default_capacity() -> f64 {
    1.0
}

impl Resource {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Resource {
            id: id.into(),
            name: name.into(),
            kind: String::new(),
            unit: String::new(),
            cost: 0.0,
            capacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineTask {
    pub task_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<Date>,
    #[serde(default)]
    pub duration_days: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Baseline {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default)]
    pub tasks: Vec<BaselineTask>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_app_version")]
    pub app_version: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub package: String,
    pub start_date: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_date: Option<Date>,
    #[serde(default)]
    pub calendar: WorkCalendar,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub resources: Vec<Resource>,
    #[serde(default)]
    pub baselines: Vec<Baseline>,
    #[serde(default)]
    pub progress_history: Vec<serde_json::Value>,
    #[serde(default)]
    pub resource_chart: serde_json::Value,
    #[serde(default)]
    pub timeline: serde_json::Value,
    /// Company / contractor, used when writing MSPDI.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub company: String,
}

fn default_schema_version() -> u32 {
    2
}

fn default_app_version() -> String {
    "0.1.0".to_string()
}

impl Project {
    pub fn new(id: impl Into<String>, name: impl Into<String>, start_date: Date) -> Self {
        Project {
            schema_version: 2,
            app_version: default_app_version(),
            id: id.into(),
            name: name.into(),
            package: String::new(),
            start_date,
            report_date: None,
            calendar: WorkCalendar::default(),
            tasks: Vec::new(),
            resources: Vec::new(),
            baselines: Vec::new(),
            progress_history: Vec::new(),
            resource_chart: serde_json::Value::Null,
            timeline: serde_json::Value::Null,
            company: String::new(),
        }
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.tasks.iter().position(|t| t.id == id)
    }

    /// A task is a summary when it is flagged as one or when the next task is
    /// one level deeper (outline based detection).
    pub fn is_summary_at(&self, i: usize) -> bool {
        if self.tasks[i].kind == TaskKind::Summary {
            return true;
        }
        match self.tasks.get(i + 1) {
            Some(next) => next.level > self.tasks[i].level,
            None => false,
        }
    }

    pub fn summary_flags(&self) -> Vec<bool> {
        (0..self.tasks.len()).map(|i| self.is_summary_at(i)).collect()
    }

    /// Normalise kinds so summaries/milestones are consistent before export.
    pub fn normalise(&mut self) {
        let flags = self.summary_flags();
        for (i, task) in self.tasks.iter_mut().enumerate() {
            if flags[i] {
                task.kind = TaskKind::Summary;
            } else if task.duration_days == 0 {
                task.kind = TaskKind::Milestone;
            } else if task.kind == TaskKind::Summary {
                task.kind = TaskKind::Task;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_type_mspdi_roundtrip() {
        for t in [LinkType::FS, LinkType::SS, LinkType::FF, LinkType::SF] {
            assert_eq!(LinkType::from_mspdi(t.to_mspdi()), t);
        }
    }

    #[test]
    fn summary_detection_by_level() {
        let mut p = Project::new("p", "demo", Date::new(2026, 12, 1));
        let mut a = Task::new("a", "parent", 0);
        a.level = 0;
        let mut b = Task::new("b", "child", 2);
        b.level = 1;
        p.tasks = vec![a, b];
        assert!(p.is_summary_at(0));
        assert!(!p.is_summary_at(1));
    }
}
