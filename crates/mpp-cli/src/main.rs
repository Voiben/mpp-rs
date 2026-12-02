//! `mpp-rs` — command line front end for the Rust project scheduler.

use anyhow::{bail, Context, Result};
use mpp_core::{
    render_schedule, render_validation, schedule, validate, Date, Link, LinkType, Project, Task,
    TaskKind, WorkCalendar,
};
use mpp_io::{json, mpp, mspdi};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = run() {
        eprintln!("LỖI: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return Ok(());
    }
    let rest = &args[1..];
    match args[0].as_str() {
        "info" => cmd_info(rest),
        "validate" => cmd_validate(rest),
        "schedule" => cmd_schedule(rest),
        "import" => cmd_import(rest),
        "export" => cmd_export(rest),
        "demo" => cmd_demo(rest),
        "bridge" => cmd_bridge(rest),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        other => bail!("lệnh không hợp lệ: {other} (xem: mpp-rs help)"),
    }
}

fn print_help() {
    println!(
        r#"mpp-rs — công cụ lập tiến độ thi công (Rust)

CÁCH DÙNG:
  mpp-rs <lệnh> [tùy chọn]

LỆNH:
  info <file>                 Xem thông tin dự án (.json | .xml | .mpp)
  validate <file>             Kiểm tra cấu trúc, liên kết, vòng lặp
  schedule <file> [--json]    Chạy CPM, in bảng tiến độ + đường găng
  import <file.xml|mpp> [-o out.json]
                              Nhập MS Project XML / MPP -> .tiendo.json
  export <file> --format json|xml|mpp [-o out]
                              Xuất dự án (mpp cần bridge MPXJ)
  demo [-o <thư mục>]         Tạo dự án MEP mẫu + xuất json/xml/mpp
  bridge                      Kiểm tra bridge MPXJ (Java + jar)

VÍ DỤ:
  mpp-rs demo -o out
  mpp-rs schedule out/demo.tiendo.json
  mpp-rs export out/demo.tiendo.json --format mpp -o out/demo.mpp
  mpp-rs import tien-do.xml -o tien-do.tiendo.json
"#
    );
}

// ---------------------------------------------------------------------------
// Argument parsing
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Args {
    positional: Vec<String>,
    flags: Vec<String>,
    opts: HashMap<String, String>,
}

impl Args {
    fn parse(raw: &[String]) -> Self {
        const VALUE_OPTS: &[&str] = &["-o", "--out", "--format", "--name", "--start", "--sheet"];
        let mut a = Args::default();
        let mut i = 0;
        while i < raw.len() {
            let s = &raw[i];
            if let Some(v) = s.strip_prefix("--") {
                if let Some((k, val)) = v.split_once('=') {
                    a.opts.insert(k.to_string(), val.to_string());
                } else if VALUE_OPTS.contains(&s.as_str()) && i + 1 < raw.len() {
                    a.opts.insert(v.to_string(), raw[i + 1].clone());
                    i += 1;
                } else {
                    a.flags.push(v.to_string());
                }
            } else if s == "-o" && i + 1 < raw.len() {
                a.opts.insert("o".to_string(), raw[i + 1].clone());
                i += 1;
            } else if let Some(f) = s.strip_prefix('-') {
                if !f.is_empty() {
                    a.flags.push(f.to_string());
                }
            } else {
                a.positional.push(s.clone());
            }
            i += 1;
        }
        a
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name)
    }

    fn opt(&self, name: &str) -> Option<&str> {
        self.opts.get(name).map(|s| s.as_str())
    }

    fn input(&self) -> Result<PathBuf> {
        self.positional
            .first()
            .map(PathBuf::from)
            .context("thiếu đường dẫn file đầu vào")
    }
}

fn load(path: &Path) -> Result<Project> {
    let p = json::load_any(path)?;
    if p.tasks.is_empty() {
        eprintln!("CẢNH BÁO: dự án không có công việc nào.");
    }
    Ok(p)
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

fn cmd_info(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let path = args.input()?;
    let p = load(&path)?;
    let res = schedule(&p);
    let links: usize = p.tasks.iter().map(|t| t.links.len()).sum();

    println!("File          : {}", path.display());
    println!("Dự án         : {}", p.name);
    if !p.package.is_empty() {
        println!("Gói thầu      : {}", p.package);
    }
    println!("Bắt đầu       : {}", p.start_date);
    println!(
        "Kết thúc      : {}",
        res.project_finish.map(|d| d.to_iso()).unwrap_or_else(|| "-".into())
    );
    println!("Thời gian     : {} ngày làm việc", res.project_duration);
    println!("Công việc     : {} ({} dòng tổng)", p.tasks.len(), p.summary_flags().iter().filter(|b| **b).count());
    println!("Liên kết      : {links}");
    println!(
        "Lịch làm việc : {:?} (CN=0 ... T7=6), {} ngày nghỉ",
        p.calendar.working_weekdays(),
        p.calendar.holidays.len()
    );
    println!("Đường găng    : {} công việc", res.critical_path.len());
    println!(
        "Đọc .mpp      : {}",
        if mpp::Bridge::is_ready() {
            "sẵn sàng (MPXJ/Java)"
        } else {
            "chưa cài (chạy scripts/setup-bridge.ps1)"
        }
    );
    println!(
        "Ghi .mpp      : {}",
        if mpp::MppWriter::is_ready() {
            "sẵn sàng (pymppwriter/Python)"
        } else {
            "chưa cài (chạy scripts/setup-bridge.ps1)"
        }
    );
    if !res.errors.is_empty() {
        println!("\nLỖI:");
        for e in &res.errors {
            println!("  - {e}");
        }
    }
    Ok(())
}

fn cmd_validate(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let path = args.input()?;
    let p = load(&path)?;
    let rep = validate(&p);
    print!("{}", render_validation(&rep));
    if !rep.is_valid() {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_schedule(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let path = args.input()?;
    let p = load(&path)?;
    let res = schedule(&p);

    if args.flag("json") {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else {
        print!("{}", render_schedule(&p, &res));
    }

    if !res.is_ok() {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_import(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let input = args.input()?;
    let out = args
        .opt("o")
        .map(PathBuf::from)
        .unwrap_or_else(|| default_output(&input, "tiendo.json"));

    let ext = json::extension(&input);
    let project = match ext.as_str() {
        "xml" | "mspdi" => {
            let text = std::fs::read_to_string(&input)
                .with_context(|| format!("không đọc được {}", input.display()))?;
            let (p, report) = mspdi::import(&text)?;
            println!(
                "Đã đọc MSPDI: {} công việc, {} liên kết, {} ngày nghỉ",
                report.task_count, report.link_count, report.holiday_count
            );
            for w in &report.warnings {
                println!("  ! {w}");
            }
            p
        }
        "mpp" => {
            println!("Đang chuyển .mpp bằng MPXJ...");
            mpp::import_mpp(&input)?
        }
        "xlsx" | "xlsm" | "xls" => {
            let sheet = args.opt("sheet");
            let (p, report) = mpp_io::excel::import(&input, sheet)?;
            println!(
                "Đã đọc Excel: {} công việc, {} liên kết",
                p.tasks.len(),
                p.tasks.iter().map(|t| t.links.len()).sum::<usize>()
            );
            for w in &report.warnings {
                println!("  ! {w}");
            }
            if !report.errors.is_empty() {
                for e in &report.errors {
                    eprintln!("  LỖI: {e}");
                }
                bail!("Excel có {} lỗi dữ liệu, dừng import", report.errors.len());
            }
            p
        }
        other => bail!("import không hỗ trợ .{other} (dùng .xml, .xlsx hoặc .mpp)"),
    };

    let rep = validate(&project);
    if !rep.is_valid() {
        eprintln!("CẢNH BÁO: dự án có lỗi cấu trúc, vẫn ghi JSON. Chi tiết: mpp-rs validate");
    }

    json::save(&project, &out)?;
    let res = schedule(&project);
    println!(
        "Đã ghi {} — {} công việc, kết thúc {} ({} ngày làm việc)",
        out.display(),
        project.tasks.len(),
        res.project_finish
            .map(|d| d.to_iso())
            .unwrap_or_else(|| "-".into()),
        res.project_duration
    );
    Ok(())
}

fn cmd_export(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let input = args.input()?;
    let p = load(&input)?;

    let format = args
        .opt("format")
        .map(|s| s.to_ascii_lowercase())
        .or_else(|| {
            args.opt("o")
                .map(|o| json::extension(Path::new(o)))
                .filter(|e| !e.is_empty())
        })
        .unwrap_or_else(|| "xml".to_string());

    let out = args
        .opt("o")
        .map(PathBuf::from)
        .unwrap_or_else(|| default_output(&input, &format));

    match format.as_str() {
        "json" => {
            json::save(&p, &out)?;
            println!("Đã ghi JSON: {}", out.display());
        }
        "xml" | "mspdi" => {
            let xml = mspdi::export(&p);
            std::fs::write(&out, xml)
                .with_context(|| format!("không ghi được {}", out.display()))?;
            println!("Đã ghi MS Project XML: {}", out.display());
        }
        "mpp" => {
            mpp::export_mpp(&p, &out)?;
            let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            println!(
                "Đã ghi MS Project .mpp: {} ({} KB)",
                out.display(),
                size / 1024
            );
        }
        other => bail!("--format không hợp lệ: {other} (json | xml | mpp)"),
    }
    Ok(())
}

fn cmd_bridge(raw: &[String]) -> Result<()> {
    let _ = Args::parse(raw);

    println!("== Đọc .mpp — MPXJ (Java) ==");
    match mpp::Bridge::discover() {
        Ok(b) => {
            println!("  Java   : {}", b.java.display());
            println!("  Bridge : {}", b.jar.display());
            println!("  Lib    : {}", b.lib_dir.display());
            println!("  Trạng thái: sẵn sàng");
        }
        Err(e) => println!("  Chưa sẵn sàng: {e:#}"),
    }

    println!();
    println!("== Ghi .mpp — pymppwriter (Python) ==");
    match mpp::MppWriter::discover() {
        Ok(w) => {
            println!("  Python   : {}", w.python.display());
            println!("  Script   : {}", w.script.display());
            println!("  Template : {}", w.template.display());
            println!("  Trạng thái: sẵn sàng");
        }
        Err(e) => println!("  Chưa sẵn sàng: {e:#}"),
    }

    println!();
    println!("Cài đặt: powershell -ExecutionPolicy Bypass -File scripts/setup-bridge.ps1");
    Ok(())
}

fn default_output(input: &Path, ext: &str) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("project");
    let name = if ext.contains('.') {
        format!("{stem}.{ext}")
    } else {
        format!("{stem}.{ext}")
    };
    input.with_file_name(name)
}

// ---------------------------------------------------------------------------
// Demo project (MEP / HVAC / PCCC)
// ---------------------------------------------------------------------------

fn cmd_demo(raw: &[String]) -> Result<()> {
    let args = Args::parse(raw);
    let out_dir = args
        .opt("o")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out"));
    std::fs::create_dir_all(&out_dir)?;

    let project = demo_project();

    let json_path = out_dir.join("demo.tiendo.json");
    let xml_path = out_dir.join("demo.xml");
    json::save(&project, &json_path)?;
    std::fs::write(&xml_path, mspdi::export(&project))?;

    println!("Đã tạo dự án mẫu:");
    println!("  {}", json_path.display());
    println!("  {}", xml_path.display());

    let mpp_path = out_dir.join("demo.mpp");
    match mpp::export_mpp(&project, &mpp_path) {
        Ok(()) => println!("  {} (MS Project .mpp)", mpp_path.display()),
        Err(e) => println!("  ! chưa xuất được .mpp: {e:#}"),
    }

    let res = schedule(&project);
    println!();
    print!("{}", render_schedule(&project, &res));
    Ok(())
}

fn demo_project() -> Project {
    let mut p = Project::new(
        "ntl108-mep",
        "NTL108 — Tiến độ thi công MEP (mẫu)",
        Date::new(2026, 12, 1),
    );
    p.package = "Gói thầu MEP".into();
    p.company = "Nhà thầu cơ điện".into();
    p.calendar = WorkCalendar::from_weekdays(
        &[1, 2, 3, 4, 5, 6],
        vec![Date::new(2027, 1, 1), Date::new(2027, 2, 8)],
    );

    let t = |id: &str, name: &str, dur: i64, level: u32, links: Vec<(&str, LinkType, i64)>| {
        let mut task = Task::new(id, name, dur);
        task.level = level;
        for (from, lt, lag) in links {
            task.links.push(Link::new(from, lt, lag));
        }
        task
    };

    let mut tasks = Vec::new();
    tasks.push({
        let mut s = Task::new("s0", "NTL108 — MEP", 0);
        s.kind = TaskKind::Summary;
        s.level = 0;
        s
    });

    tasks.push(t("s1", "01. Chuẩn bị & Shop drawing", 0, 1, vec![]));
    tasks.push(t("1.1", "Khảo sát hiện trường", 2, 2, vec![]));
    tasks.push(t("1.2", "Shop drawing HVAC", 5, 2, vec![("1.1", LinkType::FS, 0)]));
    tasks.push(t("1.3", "Shop drawing PCCC", 4, 2, vec![("1.2", LinkType::SS, 1)]));
    tasks.push(t("1.4", "Phê duyệt shop drawing", 3, 2, vec![("1.2", LinkType::FS, 0)]));

    tasks.push(t("s2", "02. Cung cấp thiết bị", 0, 1, vec![]));
    tasks.push(t("2.1", "Đặt hàng AHU/FCU", 10, 2, vec![("1.4", LinkType::FS, 1)]));
    tasks.push(t("2.2", "Sản xuất ống gió", 12, 2, vec![("2.1", LinkType::SS, 2)]));
    tasks.push(t("2.3", "Giao thiết bị về công trường", 3, 2, vec![("2.1", LinkType::FS, 0)]));

    tasks.push(t("s3", "03. Thi công lắp đặt", 0, 1, vec![]));
    tasks.push(t("3.1", "Lắp đặt giá treo", 4, 2, vec![("2.3", LinkType::FS, 0)]));
    tasks.push(t("3.2", "Lắp đặt ống gió", 10, 2, vec![("3.1", LinkType::FS, 0)]));
    tasks.push(t("3.3", "Lắp đặt AHU/FCU", 6, 2, vec![("3.2", LinkType::SS, 3)]));
    tasks.push(t("3.4", "Lắp đặt ống nước PCCC", 8, 2, vec![("3.2", LinkType::SS, 2)]));
    tasks.push(t("3.5", "Đi dây điện động lực", 7, 2, vec![("3.3", LinkType::SS, 1)]));

    tasks.push(t("s4", "04. Thử nghiệm & Bàn giao", 0, 1, vec![]));
    tasks.push(t("4.1", "Thử kín ống gió", 2, 2, vec![("3.2", LinkType::FS, 0)]));
    tasks.push(t("4.2", "Cân chỉnh lưu lượng gió", 3, 2, vec![("4.1", LinkType::FS, 0)]));
    tasks.push(t("4.3", "Thử nghiệm PCCC", 2, 2, vec![("3.4", LinkType::FS, 0)]));
    tasks.push(t("4.4", "Nghiệm thu bàn giao", 1, 2, vec![
        ("4.2", LinkType::FS, 0),
        ("4.3", LinkType::FS, 0),
        ("3.5", LinkType::FS, 0),
    ]));

    p.tasks = tasks;
    p.normalise();
    p
}
