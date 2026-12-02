# QA Checklist — mpp-rs 0.1.0 (Windows x64)

Tài liệu này dùng để nghiệm thu bộ cài `mpp-rs` — công cụ lập tiến độ thi công
MEP, tương thích dữ liệu với web tool `.tiendo.json` và xuất được file
Microsoft Project `.mpp`.

> **Nguyên tắc:** mọi kết quả phải đối chiếu với `docs/EXPECTED-RESULTS.md`.
> Không chấp nhận “chạy không lỗi” nếu số liệu ngày/float/số công việc sai.

---

## 0. Thông tin bộ cài

| Mục | Giá trị |
| :--- | :--- |
| Sản phẩm | `mpp-rs` |
| Phiên bản | `0.1.0` |
| Nền tảng | Windows 10/11 x64 |
| File chạy | `bin\mpp-rs.exe` (bản release, không cần cài Rust) |
| Mã kiểm tra | `SHA256SUMS.txt` ở thư mục gốc |
| Ngày đóng gói | xem `VERSION.txt` |

---

## 1. Yêu cầu môi trường

| Thành phần | Bắt buộc | Dùng cho |
| :--- | :---: | :--- |
| Windows 10/11 x64 | Có | Chạy `mpp-rs.exe` |
| Python 3.10+ | Chỉ khi test **ghi** `.mpp` | `pymppwriter` |
| JDK/JRE 17+ | Chỉ khi test **đọc** `.mpp` | MPXJ bridge |
| Microsoft Project 2010+ (bản quyền) | Chỉ khi mở file `.mpp` để đối chiếu | Kiểm tra thực quan |
| File `.mpp` trống do MS Project tạo | Chỉ khi test **ghi** `.mpp` | Template cho `pymppwriter` |

Bộ cài **không kèm** `templates\template.mpp` mặc định, vì template là dữ liệu
dự án thật của kỹ sư. QA cần một file `.mpp` trống hợp lệ:

1. Mở Microsoft Project bản quyền.
2. Tạo project trống, `Save As` → `.mpp`.
3. Chạy:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -TemplatePath "D:\qa\blank.mpp"
   ```

Nếu chỉ nghiệm thu JSON/XML (không test `.mpp`), bỏ qua bước template; các ca
`.mpp` sẽ được đánh dấu `SKIP`.

---

## 2. Cài đặt

```powershell
# 1. Giải nén, mở PowerShell tại thư mục gốc bộ cài
# 2. Cài pymppwriter từ wheel offline + nhận template (nếu có)
powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -TemplatePath "D:\qa\blank.mpp"

# 3. Kiểm tra bridge
.\bin\mpp-rs.exe bridge
```

`install-qa.ps1` sẽ:

- Kiểm tra `bin\mpp-rs.exe`.
- Cài `pymppwriter` + `olefile` từ `vendor\*.whl` (không cần Internet).
- Copy template vào `templates\template.mpp` nếu truyền `-TemplatePath`.
- In trạng thái đọc/ghi `.mpp`.

Nếu máy QA không có Python, bỏ qua bước cài; công cụ vẫn chạy đầy đủ với
`.json` và `.xml`.

---

## 3. Kiểm thử tự động

```powershell
# Cách 1: nháy đúp
scripts\qa-smoke.cmd

# Cách 2: PowerShell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qa-smoke.ps1
```

Kết quả mong đợi:

```
TONG KET: 16 PASS, 0 FAIL, 2 SKIP     (không có template)
TONG KET: 18 PASS, 0 FAIL, 0 SKIP     (có template + Java + Python)
```

- `SKIP` chỉ hợp lệ khi thiếu template/Python/Java; ghi rõ lý do vào biên bản.
- Mã thoát `1` nếu có bất kỳ `FAIL`.
- File kiểm thử được ghi vào `qa-out\` để đính kèm biên bản.

---

## 4. Kiểm thử thủ công

Mỗi ca ghi `PASS` / `FAIL` và **số liệu thực tế**, không chỉ chụp màn hình.

### 4.1. Nhóm CLI / dữ liệu

| ID | Mục tiêu | Lệnh | Kết quả mong đợi |
| :--- | :--- | :--- | :--- |
| M-01 | Trợ giúp | `bin\mpp-rs.exe help` | Exit 0, in danh sách lệnh |
| M-02 | Tạo dự án mẫu | `bin\mpp-rs.exe demo -o qa-out` | Sinh `demo.tiendo.json`, `demo.xml`, `demo.mpp` (nếu có bridge) |
| M-03 | Thông tin dự án | `bin\mpp-rs.exe info qa-out\demo.tiendo.json` | 21 công việc (5 dòng tổng), 17 liên kết, 44 ngày, kết thúc `2027-01-21` |
| M-04 | Kiểm tra cấu trúc | `bin\mpp-rs.exe validate qa-out\demo.tiendo.json` | `0 lỗi`, exit 0 |
| M-05 | Bảng tiến độ | `bin\mpp-rs.exe schedule qa-out\demo.tiendo.json` | Bảng 21 dòng, đường găng 12 công việc, đúng ngày trong `EXPECTED-RESULTS.md` |
| M-06 | JSON cho máy đọc | `bin\mpp-rs.exe schedule qa-out\demo.tiendo.json --json` | JSON hợp lệ: `tasks=21`, `project_duration=44`, `project_finish=2027-01-21`, `critical_path=12` |
| M-07 | Xuất MSPDI XML | `bin\mpp-rs.exe export qa-out\demo.tiendo.json --format xml -o qa-out\demo.xml` | 22 thẻ `<Task>` (1 dòng gốc UID 0 + 21 việc), `<FinishDate>2027-01-21` |
| M-08 | Nhập MSPDI XML | `bin\mpp-rs.exe import qa-out\demo.xml -o qa-out\from-xml.json` | 21 công việc, 17 liên kết |
| M-09 | Xuất JSON | `bin\mpp-rs.exe export qa-out\demo.tiendo.json --format json -o qa-out\copy.json` | `schemaVersion=2`, 21 công việc |

### 4.2. Nhóm Excel import

| ID | Mục tiêu | Lệnh | Kết quả mong đợi |
| :--- | :--- | :--- | :--- |
| M-E1 | Nhập Excel auto-detect | `bin\mpp-rs.exe import samples\mau-tien-do.xlsx -o qa-out\from-excel.json` | Exit 0, 9 công việc, 3 liên kết, bắt đầu `2026-12-01` |
| M-E2 | Chỉ định sheet | `bin\mpp-rs.exe import samples\mau-tien-do.xlsx --sheet "Tiến độ" -o qa-out\from-excel-sheet.json` | Như M-E1 |
| M-E3 | Validate sau nhập | `bin\mpp-rs.exe validate qa-out\from-excel.json` | Exit 0, không lỗi (3 link hợp lệ, ID tự sinh `task-excel-N`) |
| M-E4 | CPM từ Excel | `bin\mpp-rs.exe schedule qa-out\from-excel.json` | Bảng hiển thị, kết thúc hợp lý, không vòng lặp |
| M-E5 | Xuất qua XML | `bin\mpp-rs.exe export qa-out\from-excel.json --format xml -o qa-out\from-excel.xml` | File XML hợp lệ |
| M-E6 | Xuất sang `.mpp` | `bin\mpp-rs.exe export qa-out\from-excel.json --format mpp -o qa-out\from-excel.mpp` | File `.mpp` > 100 KB (nếu có bridge) |

### 4.3. Nhóm CPM / biên

| ID | Mục tiêu | Lệnh | Kết quả mong đợi |
| :--- | :--- | :--- | :--- |
| M-10 | Milestone cuối dự án | `bin\mpp-rs.exe schedule samples\minimal.json` | Kết thúc `2026-12-09`, 7 ngày; `t3` đúng `2026-12-09` |
| M-11 | Vòng lặp liên kết | `bin\mpp-rs.exe validate samples\bad-cycle.json` | Exit **2**, mã `link-cycle` |
| M-12 | Liên kết thiếu | `bin\mpp-rs.exe validate samples\bad-missing-link.json` | Exit **2**, mã `link-missing` |
| M-13 | Trùng ID | `bin\mpp-rs.exe validate samples\bad-dup-id.json` | Exit **2**, mã `task-id-dup` |
| M-14 | Định dạng lạ | `bin\mpp-rs.exe info qa-out\not-a-project.txt` | Exit **1**, báo định dạng không hỗ trợ |

### 4.4. Nhóm `.mpp` (bắt buộc nếu có template + Java/Python)

| ID | Mục tiêu | Lệnh | Kết quả mong đợi |
| :--- | :--- | :--- | :--- |
| M-15 | Bridge sẵn sàng | `bin\mpp-rs.exe bridge` | Cả "Đọc .mpp" và "Ghi .mpp" báo `sẵn sàng` |
| M-16 | Ghi `.mpp` | `bin\mpp-rs.exe export qa-out\demo.tiendo.json --format mpp -o qa-out\demo.mpp` | Exit 0, file > 100 KB, 8 byte đầu `D0 CF 11 E0 A1 B1 1A E1` (OLE2) |
| M-17 | Đọc lại `.mpp` | `bin\mpp-rs.exe import qa-out\demo.mpp -o qa-out\back.json` | 21 công việc, 17 liên kết, ngày và tên tiếng Việt không lỗi |
| M-18 | Tên file tiếng Việt | `bin\mpp-rs.exe export "qa-out\Tiến độ MEP thử nghiệm.json" --format mpp -o "qa-out\Tiến độ MEP thử nghiệm.mpp"` | Tạo file thành công, mở được |
| M-19 | Mở bằng MS Project | Mở `qa-out\demo.mpp` bằng Microsoft Project | Không hiện cảnh báo "repair"; đủ 21 dòng, 17 liên kết, đúng ngày |
| M-20 | Lưu lại từ MS Project | Trong MS Project: `Save As` → `.mpp` mới → `mpp-rs import` file mới | Số công việc/liên kết không đổi |

> **M-19/M-20 là tiêu chí quan trọng nhất.** Nếu file mở được bằng công cụ của
> mình nhưng MS Project báo lỗi/repair, đánh `FAIL` và đính kèm file.

### 4.5. Đối chiếu dữ liệu thật (khuyến nghị)

| ID | Mục tiêu | Cách làm | Kết quả mong đợi |
| :--- | :--- | :--- | :--- |
| M-21 | Dự án thật | `bin\mpp-rs.exe import <du-an-that>.mpp -o qa-out\real.json` | Đọc được; số công việc/liên kết khớp file gốc |
| M-22 | Vòng tròn đầy đủ | `.mpp → json → CPM → .mpp` rồi mở lại bằng MS Project | Ngày bắt đầu/kết thúc, tên, liên kết giữ nguyên |

---

## 5. Tiêu chí nghiệm thu

Đạt khi **tất cả** điều sau đúng:

1. `qa-smoke.ps1` không có `FAIL`; mọi `SKIP` có lý do hợp lệ.
2. M-03, M-05, M-06 khớp **chính xác** bảng trong `docs/EXPECTED-RESULTS.md`.
3. M-11 → M-14 trả đúng mã thoát và mã lỗi.
4. Nếu test `.mpp`: M-16 → M-19 đạt, đặc biệt MS Project mở file **không repair**.
5. Không có lỗi Unicode: tên tiếng Việt trong `.json`, `.xml`, `.mpp` đọc lại
   không bị `?`, `Ã`, hay mất dấu.

---

## 6. Hạn chế đã biết (không tính là bug trong đợt này)

- **Chưa có giao diện Gantt**: chỉ CLI + file. Web tool hiện có vẫn dùng để xem.
- **Chưa san tải tài nguyên** (resource leveling) và chưa ghi baseline/timephased
  vào `.mpp` (pymppwriter chưa hỗ trợ).
- **Lịch riêng từng công việc** trong `.mpp` chưa map; dùng lịch dự án.
- **Chất lượng `.mpp` phụ thuộc template**: template càng "sạch" (project trống
  do MS Project tạo) thì file xuất càng giống chuẩn.
- **Đọc `.mpp` cần Java**: nếu máy QA không có JDK/JRE 17+, chỉ test được
  JSON/XML.
- **Ghi `.mpp` cần Python + template**: không có template thì không ghi được.
- **Dự án kết thúc bằng milestone**: đã sửa để ngày kết thúc dự án và dòng tổng
  bao gồm ngày milestone (trước đây lùi 1 ngày). Ca M-10 kiểm tra đúng điều này.
- **Excel import — ngày là "advisor only"**: ngày bắt đầu/kết thúc được đọc nhưng
  không tạo ràng buộc CPM cứng. Độ dài từ công thức (nếu có) hoặc tính từ ngày
  (nếu có cả start+end). Chi tiết tại `docs/EXCEL-IMPORT.md`.

---

## 7. Mẫu báo lỗi

Gửi kèm:

```
Mã ca:            M-__
Bộ cài:           mpp-rs 0.1.0 (SHA256: ...)
Windows:          Windows __ __-bit
Python:           python --version
Java:             java -version
Template:         tên file .mpp + nơi tạo (MS Project phiên bản nào)

Lệnh đã chạy:
  ...

Kết quả mong đợi:
  ...

Kết quả thực tế:
  ...

File đính kèm:
  - qa-out\... (json/xml/mpp)
  - ảnh chụp MS Project nếu lỗi hiển thị
```
