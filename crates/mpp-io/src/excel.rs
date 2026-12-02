//! Excel schedule import. Dates are advisory; CPM remains unconstrained.
use anyhow::{Context, Result};
use calamine::{open_workbook_auto, Data, Reader};
use mpp_core::{Date, Link, LinkType, Project, Task};
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct ImportReport { pub warnings: Vec<String>, pub errors: Vec<String> }

fn text(v: &Data) -> String { match v {
    Data::Empty => String::new(), Data::String(s) => s.trim().to_string(),
    Data::Int(n) => n.to_string(), Data::Float(n) => if n.fract()==0.0 { format!("{n:.0}") } else { n.to_string() },
    Data::Bool(b) => b.to_string(), Data::DateTimeIso(s) => s.clone(), Data::DurationIso(s) => s.clone(),
    Data::DateTime(d) => { let (y,m,day,_,_,_,_) = d.to_ymd_hms_milli(); format!("{day:02}/{m:02}/{y:04}") },
    Data::Error(e) => format!("{e:?}"),
} }
fn role(s: &str) -> &'static str { let x=s.trim().to_lowercase();
    if ["stt","id","no","tt","cost"].contains(&x.as_str()) {"none"}
    else if x.contains('%')||x.contains("tiến độ")||x.contains("percent")||x.contains("phần trăm") {"percent"}
    else if x.contains("ghi chú")||x.contains("note")||x.contains("remark") {"note"}
    else if x.contains("nguồn lực")||x.contains("resource")||x.contains("nhân công") {"resources"}
    else if x.contains("bắt đầu")||x.contains("khởi công")||x=="bđ"||x=="start" {"start"}
    else if x.contains("kết thúc")||x.contains("hoàn thành")||x=="kt"||x=="finish" {"end"}
    else if x.contains("wbs")||x=="mã"||x.contains("mã cv") {"wbs"}
    else if x.contains("predecessor")||x.contains("tiền nhiệm")||x.contains("liên kết")||x=="link" {"predecessor"}
    else if (x.contains("thời lượng")||x.contains("duration")||x=="ngày"||x.contains("số ngày")) && !x.contains("bắt đầu") && !x.contains("kết thúc") {"duration"}
    else if x.contains("tên")||x.contains("công việc")||x.contains("task name")||x.contains("hạng mục")||x=="name" {"name"} else {""}
}
fn date(s: &str) -> Option<Date> { let s=s.trim(); if s.is_empty()||s=="-"||s=="—" {return None}; Date::parse(s) }
fn duration(s: &str, report: &mut ImportReport, row: usize) -> i64 { let x=s.trim().replace(",", "."); if x.is_empty(){return 1}; if x.to_lowercase().contains("tháng")||x.to_lowercase().contains("month"){report.errors.push(format!("dòng {row}: thời lượng tháng không hỗ trợ"));return 0}; let n=x.split_whitespace().next().and_then(|v|v.parse::<f64>().ok()).unwrap_or(1.0); if n<0.0 {report.errors.push(format!("dòng {row}: thời lượng âm"));0} else {n.ceil() as i64} }
fn links(s: &str, ids: &[String], current: usize, report: &mut ImportReport) -> Vec<Link> { let mut out=Vec::new(); for token in s.split(&[',',';'][..]) { let t=token.trim(); if t.is_empty()||t=="-"||t=="—" {continue}; let mut p=t.split_whitespace(); let n=p.next().and_then(|x|x.parse::<usize>().ok()); let Some(n)=n else {report.errors.push(format!("dòng {}: link sai: {t}",current+1));continue}; if n==0||n>ids.len()||n==current+1 {report.errors.push(format!("dòng {}: link ngoài phạm vi/tự liên kết: {t}",current+1));continue}; let rest=p.collect::<Vec<_>>().join("").to_uppercase(); let typ=if rest.contains("SS"){LinkType::SS}else if rest.contains("FF"){LinkType::FF}else if rest.contains("SF"){LinkType::SF}else{LinkType::FS}; let lag=rest.replace("FS","").replace("SS","").replace("FF","").replace("SF","").replace('+',"").parse().unwrap_or(0); out.push(Link::new(ids[n-1].clone(),typ,lag)); } out }

pub fn import(path: &Path, sheet: Option<&str>) -> Result<(Project, ImportReport)> {
    let mut wb=open_workbook_auto(path).with_context(||format!("không mở được Excel {}",path.display()))?;
    let name=sheet.map(str::to_string).or_else(||wb.sheet_names().iter().find(|s|{let x=s.to_lowercase();x.contains("wbs")||x.contains("tiến độ")||x.contains("task")}).cloned()).or_else(||wb.sheet_names().first().cloned()).context("Excel không có sheet")?;
    let range=wb.worksheet_range(&name).with_context(||format!("không đọc được sheet {name}"))?;
    let rows: Vec<Vec<String>>=range.rows().map(|r|r.iter().map(text).collect()).collect();
    let mut report=ImportReport::default(); let mut header=0; let mut cols=std::collections::HashMap::new();
    for (i,r) in rows.iter().take(10).enumerate(){let mut found=0; for (j,v) in r.iter().enumerate(){let z=role(v);if !z.is_empty(){found+=1;cols.entry(z).or_insert(j);}} if found>0 && (cols.contains_key("name")||cols.contains_key("duration")||cols.contains_key("wbs")){header=i;break}}
    if !cols.contains_key("name"){ if rows.get(header).map(|r|r.len()).unwrap_or(0)>0 {cols.insert("name",0);} else {report.errors.push("không tìm thấy cột tên công việc".into());return Err(anyhow::anyhow!("Excel thiếu cột tên công việc"));} }
    fn cell<'a>(r: &'a [String], cols: &std::collections::HashMap<&str, usize>, k: &str) -> &'a str {
        cols.get(k).and_then(|i| r.get(*i)).map(String::as_str).unwrap_or("")
    }
    let mut tasks=Vec::new(); let mut ids=Vec::new(); let mut raw_links=Vec::new(); let mut starts=Vec::new();
    for (ri,r) in rows.iter().enumerate().skip(header+1){let nm=cell(r,&cols,"name").trim();if nm.is_empty(){continue}; let id=format!("task-excel-{}",tasks.len()+1); ids.push(id.clone()); let d=duration(cell(r,&cols,"duration"),&mut report,ri+1); let w=cell(r,&cols,"wbs"); let level=w.matches('.').count() as u32; let mut t=if d==0{Task::milestone(id.clone(),nm)}else{Task::new(id.clone(),nm,d)};t.level=level;t.percent_complete=cell(r,&cols,"percent").trim_end_matches('%').replace(",", ".").parse::<f64>().unwrap_or(0.0); if t.percent_complete<1.0&&cell(r,&cols,"percent").contains('%'){t.percent_complete*=100.0}; t.note=cell(r,&cols,"note").to_string(); if !w.is_empty()&&!t.note.is_empty(){t.note=format!("Mã WBS: {w}\n{}",t.note)} else if !w.is_empty(){t.note=format!("Mã WBS: {w}")}; raw_links.push(cell(r,&cols,"predecessor").to_string()); starts.push(date(cell(r,&cols,"start"))); tasks.push(t);}
    for i in 0..tasks.len(){tasks[i].links=links(&raw_links[i],&ids,i,&mut report);}
    let start=starts.iter().flatten().min().copied().unwrap_or(Date::new(2000,1,1)); let mut p=Project::new("excel-import", "Dự án nhập từ Excel", start);p.tasks=tasks;p.normalise();Ok((p,report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_role_names() {
        assert_eq!(role("Tên công việc"), "name");
        assert_eq!(role("Thời lượng (ngày)"), "duration");
        assert_eq!(role("Predecessors"), "predecessor");
        assert_eq!(role("WBS"), "wbs");
        assert_eq!(role("Tiến độ"), "percent");
        assert_eq!(role("% hoàn thành"), "percent");
        assert_eq!(role("Ghi chú"), "note");
        assert_eq!(role("Bắt đầu"), "start");
        assert_eq!(role("Kết thúc"), "end");
        assert_eq!(role("Nguồn lực"), "resources");
        assert_eq!(role("STT"), "none");
        assert_eq!(role(""), "");
    }

    #[test]
    fn parse_dates() {
        assert_eq!(date("2026-12-01"), Some(Date::new(2026, 12, 1)));
        assert_eq!(date("01/12/2026"), Some(Date::new(2026, 12, 1)));
        assert_eq!(date("1/12/26"), Some(Date::new(2026, 12, 1)));
        assert_eq!(date("-"), None);
        assert_eq!(date(""), None);
        assert_eq!(date("—"), None);
    }

    #[test]
    fn parse_durations() {
        let mut r = ImportReport::default();
        assert_eq!(duration("5", &mut r, 1), 5);
        assert_eq!(duration("5.5", &mut r, 1), 6);
        assert_eq!(duration("", &mut r, 1), 1);
        assert_eq!(duration("-1", &mut r, 1), 0);
        assert!(!r.errors.is_empty());
    }

    #[test]
    fn parse_wbs_levels() {
        assert_eq!(role("Mã WBS"), "wbs");
        // Level = count of dots
        assert_eq!("1".matches('.').count(), 0);
        assert_eq!("1.1".matches('.').count(), 1);
        assert_eq!("1.1.1".matches('.').count(), 2);
    }
}
