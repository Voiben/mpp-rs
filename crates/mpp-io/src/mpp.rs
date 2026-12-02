//! `.mpp` support.
//!
//! Two different mechanisms, because the format is asymmetric:
//!
//! * **Import** — MPXJ (Apache-2.0, Java) is the reference *reader* for MPP. The
//!   Rust side writes a tiny Java bridge that converts MPP → MSPDI XML.
//! * **Export** — MPXJ cannot write MPP (the writer was removed years ago and the
//!   format is undocumented). `pymppwriter` (MIT, pure Python) writes native
//!   MPP14 by patching a template `.mpp` produced by a licensed Microsoft
//!   Project. The Rust side emits a JSON spec and calls it.
//!
//! Both bridges are optional: without them the tool still reads/writes MSPDI XML
//! and JSON, which Microsoft Project opens natively.

use anyhow::{bail, Context, Result};
use mpp_core::Project;
use std::path::{Path, PathBuf};
use std::process::Command;

// ---------------------------------------------------------------------------
// Java bridge (MPP reader)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Bridge {
    pub java: PathBuf,
    pub jar: PathBuf,
    pub lib_dir: PathBuf,
}

impl Bridge {
    /// Locate the Java runtime and the reader bridge artefacts.
    pub fn discover() -> Result<Self> {
        let java = std::env::var_os("MPP_JAVA")
            .map(PathBuf::from)
            .or_else(find_java)
            .context("không tìm thấy Java. Cài JDK 17+ hoặc đặt biến MPP_JAVA")?;

        let jar = std::env::var_os("MPP_BRIDGE_JAR")
            .map(PathBuf::from)
            .or_else(|| find_up(&["java-bridge/target/mpp-bridge.jar"]))
            .context(
                "không tìm thấy java-bridge/target/mpp-bridge.jar — chạy scripts/setup-bridge.ps1",
            )?;

        let lib_dir = std::env::var_os("MPP_BRIDGE_LIB")
            .map(PathBuf::from)
            .or_else(|| find_up(&["java-bridge/lib"]))
            .context("không tìm thấy java-bridge/lib — chạy scripts/setup-bridge.ps1")?;

        Ok(Bridge {
            java,
            jar,
            lib_dir,
        })
    }

    pub fn is_ready() -> bool {
        Bridge::discover().is_ok()
    }

    pub fn classpath(&self) -> String {
        format!("{};{}/*", self.jar.display(), self.lib_dir.display())
    }

    pub fn convert(&self, input: &Path, output: &Path, format: &str) -> Result<()> {
        let out = Command::new(&self.java)
            .arg("-Dfile.encoding=UTF-8")
            .arg("-cp")
            .arg(self.classpath())
            .arg("MppBridge")
            .arg(input)
            .arg(output)
            .arg(format)
            .output()
            .with_context(|| format!("không chạy được Java: {}", self.java.display()))?;

        if !out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            bail!(
                "MPXJ bridge thất bại ({}):\n{}{}",
                out.status,
                stdout.trim(),
                stderr.trim()
            );
        }
        if !output.exists() {
            bail!("bridge báo thành công nhưng không tạo được {}", output.display());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Python bridge (MPP writer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MppWriter {
    pub python: PathBuf,
    pub script: PathBuf,
    pub template: PathBuf,
}

impl MppWriter {
    pub fn discover() -> Result<Self> {
        let python = std::env::var_os("MPP_PYTHON")
            .map(PathBuf::from)
            .or_else(find_python)
            .context("không tìm thấy Python 3. Cài Python hoặc đặt biến MPP_PYTHON")?;

        let script = std::env::var_os("MPP_WRITER_SCRIPT")
            .map(PathBuf::from)
            .or_else(|| find_up(&["python-bridge/write_mpp.py"]))
            .context("không tìm thấy python-bridge/write_mpp.py")?;

        let template = std::env::var_os("MPP_TEMPLATE")
            .map(PathBuf::from)
            .or_else(|| find_up(&["templates/template.mpp"]))
            .context(
                "không tìm thấy templates/template.mpp — chép một file .mpp trống do \
                 Microsoft Project (bản quyền của bạn) tạo vào templates/template.mpp",
            )?;

        Ok(MppWriter {
            python,
            script,
            template,
        })
    }

    pub fn is_ready() -> bool {
        MppWriter::discover().is_ok()
    }

    pub fn write(&self, project: &Project, output: &Path) -> Result<()> {
        let spec = crate::mppspec::build_spec(project);
        let spec_path = temp_path("spec", "json");
        std::fs::write(&spec_path, serde_json::to_vec_pretty(&spec)?)
            .with_context(|| format!("không ghi được spec tạm {}", spec_path.display()))?;

        let result = Command::new(&self.python)
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1")
            .arg(&self.script)
            .arg("--spec")
            .arg(&spec_path)
            .arg("--template")
            .arg(&self.template)
            .arg("--out")
            .arg(output)
            .output()
            .with_context(|| format!("không chạy được Python: {}", self.python.display()));

        let _ = std::fs::remove_file(&spec_path);
        let out = result?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            bail!(
                "pymppwriter thất bại ({}):\n{}{}",
                out.status,
                stdout.trim(),
                stderr.trim()
            );
        }
        verify_mpp(output)
    }
}

/// Sanity check: OLE2 compound document signature `D0 CF 11 E0 A1 B1 1A E1`.
pub fn verify_mpp(path: &Path) -> Result<()> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("không đọc lại được {}", path.display()))?;
    const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    if bytes.len() < 512 || bytes[..8] != MAGIC {
        bail!(
            "{} không phải file MPP hợp lệ (thiếu chữ ký OLE2)",
            path.display()
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn export_mpp(project: &Project, output: &Path) -> Result<()> {
    let writer = MppWriter::discover()?;
    writer.write(project, output)
}

pub fn import_mpp(path: &Path) -> Result<Project> {
    let bridge = Bridge::discover()?;
    let tmp = temp_path("read", "xml");
    bridge.convert(path, &tmp, "xml")?;
    let text = std::fs::read_to_string(&tmp)
        .with_context(|| format!("không đọc được XML trung gian {}", tmp.display()))?;
    let _ = std::fs::remove_file(&tmp);
    let (mut project, _) = crate::mspdi::import(&text)?;

    // MPXJ sometimes fills <Name> with the temporary file name it wrote.
    let looks_like_file = project.name.trim().is_empty()
        || project.name.to_ascii_lowercase().ends_with(".xml")
        || project.name.to_ascii_lowercase().ends_with(".mpp");
    if looks_like_file {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            project.name = stem.to_string();
        }
    }

    Ok(project)
}

// ---------------------------------------------------------------------------
// Discovery helpers
// ---------------------------------------------------------------------------

fn find_java() -> Option<PathBuf> {
    if let Ok(out) = Command::new("java").arg("-version").output() {
        if out.status.success() {
            return Some(PathBuf::from("java"));
        }
    }
    let candidates = [
        r"C:\Program Files\Eclipse Adoptium",
        r"C:\Program Files\Microsoft",
        r"C:\Program Files\Java",
        r"C:\Program Files\Amazon Corretto",
        r"C:\Program Files\Zulu",
    ];
    for base in candidates {
        let base = Path::new(base);
        if !base.exists() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(base) {
            let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            dirs.sort();
            dirs.reverse();
            for dir in dirs {
                let java = dir.join("bin").join("java.exe");
                if java.exists() {
                    return Some(java);
                }
            }
        }
    }
    None
}

fn find_python() -> Option<PathBuf> {
    for exe in ["python", "python3", "py"] {
        if let Ok(out) = Command::new(exe).arg("--version").output() {
            if out.status.success() {
                return Some(PathBuf::from(exe));
            }
        }
    }
    // Common per-user installs on Windows.
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local).join("Programs").join("Python");
        if let Ok(entries) = std::fs::read_dir(&base) {
            let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            dirs.sort();
            dirs.reverse();
            for dir in dirs {
                let py = dir.join("python.exe");
                if py.exists() {
                    return Some(py);
                }
            }
        }
    }
    None
}

fn find_up(relative: &[&str]) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        while let Some(d) = dir {
            roots.push(d.clone());
            dir = d.parent().map(|p| p.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    for root in roots {
        for rel in relative {
            let p = root.join(rel);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn temp_path(kind: &str, ext: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("mpp-rs-{kind}-{stamp}.{ext}"))
}
