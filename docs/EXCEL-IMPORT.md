# Excel Schedule Import

## Status
- Module: `crates/mpp-io/src/excel.rs` (pure Rust, `calamine` 0.39)
- CLI: `mpp-rs import file.xlsx [--sheet "Sheet Name"] -o output.tiendo.json`
- Format: `.xlsx`, `.xlsm`, `.xls`

## Rules (Reference: `excelImport-7yXYNUDJ.js`)

### Header Detection
- Scan first 10 rows for a row containing role keywords.
- Winning row: has `>0` recognized roles AND contains `name` or `duration` or `wbs`.
- Fallback: if no header found, use row 0 if it has any role; else synthetic `Cột N`.
- Empty rows are dropped.

### Role Detection (normalize with `trim().toLowerCase()`)
| Role | Exact Match | Substring |
|------|------------|-----------|
| `none` | `stt`, `id`, `no`, `tt`, `cost` | `dự trữ`, `float`, `slack`, `chi phí`, `chi phi` |
| `name` | `tên`, `ten`, `công việc` | `task name`, `hạng mục`, `nội dung`, `diễn giải` |
| `duration` | `ngày`, `ngay`, `ngày công` | `thời lượng`, `số ngày`, `duration` |
| `start` | `ngày bđ`, `bđ`, `bd` | `bắt đầu`, `khởi công`, `start` |
| `end` | `ngày kt`, `kt` | `kết thúc`, `hoàn thành`, `finish` |
| `wbs` | `mã`, `ma`, `mã cv`, `mã wbs` | `wbs` |
| `predecessor` | `link`, `links`, `fs` | `liên kết`, `làm sau`, `predecessor`, `tiền nhiệm` |
| `percent` | `tiến độ` | `%`, `phần trăm`, `percent` |
| `note` | — | `ghi chú`, `note`, `remark` |
| `resources` | — | `nguồn lực`, `resource`, `nhân công` |

**Check order:** `none` → `percent` → `note` → `resources` → `start` → `end` → `wbs` → `predecessor` → `duration` → `name`.
First match wins per column.

### Row Building
- Skip rows with empty `name`.
- `stt` = sequential counter over *parsed* rows (not Excel row number).
- **Level** = count of `.` in WBS, clamped to `previous_level + 1`.
- **Kind**:
  - If followed by deeper child → `summary` (force `duration=0`, `percent=0`, strip links).
  - Else if `duration=0` → `milestone`.
  - Else → `task`.
- **IDs**: Generated as `task-excel-1`, `task-excel-2`, … (not from Excel).

### Duration Parsing
- **Blank + both start+end dates** → inclusive working days (min 1; start>end → error).
- **Blank, no dates** → 1 day + warning.
- **Contains `tháng`/`month`** → error (not supported).
- **Contains `tuần`/`week`/`wk`** → `n × workDays.len()` (fallback 6), ceil.
- **Otherwise**: comma→dot, first numeric match, ceil, negative/NaN → error.
- No ISO `PT`, no hours.

### Date Parsing
Formats (in order):
- `YYYY-MM-DD` or `YYYY/MM/DD`
- `DD/MM/YYYY` or `DD-MM-YYYY`
- `DD/MM/YY` (>50 → 19xx, ≤50 → 20xx)
- Excel serial (30000–80000, epoch 1899-12-30)
- `Date.parse()` fallback

Blank, `-`, `—` → none. Garbage → silently none.

### Percent Cell
- Strip `%` suffix.
- Comma → dot.
- If `0 < n < 1` and no `%` in text → multiply by 100.
- Clamp 0–100, round.
- Note: `.xlsx` with `%` number format holds fractions; multiply by 100.

### Links (Predecessor Cell)
- Split on `[,;]+`.
- Each token: `^(\d+)\s*(FS|SS|FF|SF)?\s*([+-]\s*\d+)?\s*(d|ngay|ngày)?$` (case-insensitive).
- Number = row **STT** (1-based, sequential, generated).
- Default type: `FS`, lag: `0`.
- Errors: STT out of range, self-link, link to/from summary, bad syntax → skip & warn.
- Duplicate (`fromId`, type) → skip.
- Blank/`-`/`—` → none.

### Resources Cell
- Split on `[,;\n]+`.
- Regex: `^([A-Za-z0-9_À-ỹ\-]+)(?:[:x\s]+(\d+(?:\.\d+)?))?`.
- Code (uppercased) + qty (rounded, >0).
- Example: `NC:10` → code=`NC`, qty=10.

### WBS & Notes
- If WBS is set and note is empty → `note = "Mã WBS: {wbs}"`.
- Else if WBS set and note not empty → `note = "Mã WBS: {wbs}\n{note}"`.
- Otherwise → `note` as-is.

## Fixture: `samples/mau-tien-do.xlsx`

| ID | WBS | Tên công việc | Loại | Thời lượng | Bắt đầu | Kết thúc | Predecessors | % | Ghi chú |
|----|-----|------------------|------|-----------|---------|----------|-------------|---|---------|
| 10 | 1 | Chuẩn bị & SD | | 0 | 2026-12-01 | | | 0 | |
| 20 | 1.1 | Khảo sát HT | task | 2 | 2026-12-01 | | | 0 | |
| 30 | 1.2 | Shop HVAC | task | 5 | 2026-12-03 | | 20FS | 0 | |
| 40 | 1.3 | Shop PCCC | task | 4 | 2026-12-04 | | 30SS+1 | 0 | |
| 50 | 1.4 | Phê duyệt | task | 3 | 2026-12-08 | | 30FS | 0 | |
| 60 | 2 | Cung cấp thiết bị | | 0 | | | | 0 | |
| 70 | 2.1 | Đặt hàng AHU | task | 10 | 2026-12-09 | | 50FS+1 | 0 | |
| 80 | 2.2 | Sản xuất ống gió | task | 12 | 2026-12-11 | | 70SS+2 | 0 | |
| 90 | 2.3 | Giao thiết bị | task | 3 | 2026-12-19 | | 70FS | 0 | |

### Expected Output (Partial)

```json
{
  "id": "excel-import",
  "name": "Dự án nhập từ Excel",
  "startDate": "2026-12-01",
  "tasks": [
    {
      "id": "task-excel-1",
      "level": 0,
      "kind": "summary",
      "name": "Chuẩn bị & SD",
      "durationDays": 0,
      "links": [],
      "percentComplete": 0,
      "note": "Mã WBS: 1"
    },
    {
      "id": "task-excel-2",
      "level": 1,
      "kind": "task",
      "name": "Khảo sát HT",
      "durationDays": 2,
      "links": [],
      "percentComplete": 0,
      "note": ""
    },
    {
      "id": "task-excel-3",
      "level": 1,
      "kind": "task",
      "name": "Shop HVAC",
      "durationDays": 5,
      "links": [
        {
          "fromId": "task-excel-2",
          "type": "FS",
          "lag": 0
        }
      ],
      "percentComplete": 0,
      "note": ""
    }
  ]
}
```

## Gates

**No header found:** `bail!("Excel thiếu cột tên công việc")`  
**Link out-of-range:** warning (skip link).  
**Duration error:** abort row + error; non-fatal (import continues).

## Tests (Unit)

- `test_detect_role_names()` — verify role keywords
- `test_parse_dates()` — date format support
- `test_parse_durations()` — duration formulas + errors
- `test_parse_wbs_levels()` — WBS dot counting
- `test_links_parsing()` — predecessor syntax

(E2E fixture test blocked by MinGW linker; run on MSVC or CI.)

## Usage

```bash
# Import with auto-detect sheet
mpp-rs import schedule.xlsx -o output.tiendo.json

# Import specific sheet
mpp-rs import schedule.xlsx --sheet "Tiến độ thi công" -o output.tiendo.json

# Check result
mpp-rs validate output.tiendo.json
mpp-rs schedule output.tiendo.json
```

## Next: Excel Export (Optional)

- Write: flatten tasks → rows, format dates, link STTS, percent as `0–100`.
- Caller: CLI `export --format xlsx` with optional template.
- Status: Future phase.
