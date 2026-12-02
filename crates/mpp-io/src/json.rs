//! JSON (`.tiendo.json`, schema v2) persistence.

use anyhow::{Context, Result};
use mpp_core::Project;
use std::path::Path;

pub fn to_json(project: &Project, pretty: bool) -> Result<String> {
    if pretty {
        Ok(serde_json::to_string_pretty(project)?)
    } else {
        Ok(serde_json::to_string(project)?)
    }
}

pub fn from_json(text: &str) -> Result<Project> {
    let project: Project = serde_json::from_str(text).context("JSON không đúng schema dự án")?;
    Ok(project)
}

pub fn save(project: &Project, path: &Path) -> Result<()> {
    let text = to_json(project, true)?;
    std::fs::write(path, text).with_context(|| format!("không ghi được {}", path.display()))?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Project> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("không đọc được {}", path.display()))?;
    from_json(&text)
}

/// Load a project from `.json`, `.xml` (MSPDI) or `.mpp` (through the MPXJ bridge).
pub fn load_any(path: &Path) -> Result<Project> {
    match extension(path).as_str() {
        "json" => load(path),
        "xml" | "mspdi" => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("không đọc được {}", path.display()))?;
            let (project, _) = crate::mspdi::import(&text)?;
            Ok(project)
        }
        "mpp" => crate::mpp::import_mpp(path),
        "xlsx" | "xlsm" | "xls" => crate::excel::import(path, None).map(|(p, _)| p),
        other => anyhow::bail!(
            "định dạng không hỗ trợ: .{other} (dùng .json, .xml hoặc .mpp)"
        ),
    }
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpp_core::{Date, Link, LinkType, Task};

    #[test]
    fn json_roundtrip() {
        let mut p = Project::new("p1", "Dự án mẫu", Date::new(2026, 12, 1));
        let mut a = Task::new("t1", "Việc A", 2);
        a.links.push(Link::new("t2", LinkType::SS, 1));
        p.tasks = vec![a, Task::milestone("t2", "Mốc")];
        let text = to_json(&p, true).unwrap();
        assert!(text.contains("\"schemaVersion\": 2"));
        let back = from_json(&text).unwrap();
        assert_eq!(back.tasks.len(), 2);
        assert_eq!(back.tasks[0].links[0].link_type, LinkType::SS);
    }

    #[test]
    fn accepts_reference_schema() {
        let text = r#"{
          "schemaVersion": 2, "appVersion": "1.0.0", "id": "project-example",
          "name": "Dự án mẫu", "package": "Gói thầu MEP",
          "startDate": "2026-12-01", "reportDate": "2026-12-01",
          "calendar": {"workDays": [1,2,3,4,5,6], "holidays": []},
          "tasks": [
            {"id":"t1","level":0,"kind":"task","name":"Việc A","durationDays":2,"links":[],"resources":[],"percentComplete":0,"note":""},
            {"id":"t2","level":0,"kind":"task","name":"Việc B","durationDays":1,"links":[{"fromId":"t1","type":"FS","lag":0}],"resources":[],"percentComplete":0,"note":""}
          ],
          "resources": [], "baselines": [], "progressHistory": [],
          "resourceChart": {"code":"ALL"}, "timeline": {"zoom":"week"}
        }"#;
        let p = from_json(text).unwrap();
        assert_eq!(p.tasks.len(), 2);
        assert_eq!(p.calendar.working_weekdays(), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(p.tasks[1].links[0].from_id, "t1");
    }
}
