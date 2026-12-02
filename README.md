# mpp-rs — công cụ lập tiến độ thi công (Rust)

Bản viết lại bằng Rust của công cụ tiến độ MEP, tương đương Microsoft Project ở
phần cốt lõi: **WBS, lịch làm việc, CPM (đường găng), tài nguyên, baseline**, và
đặc biệt là **đọc/ghi được file `.mpp` thật** — thứ mà bản web cũ chưa làm được.

```
crates/
  mpp-core/   model, lịch, CPM, kiểm tra, báo cáo      (0 dependency ngoài serde)
  mpp-io/     MSPDI XML, JSON schema v2, bridge .mpp
  mpp-cli/    binary `mpp-rs`
java-bridge/  MppBridge.java — đọc .mpp bằng MPXJ
python-bridge/write_mpp.py — ghi .mpp bằng pymppwriter
scripts/      setup-bridge.ps1 — cài đặt một lần
templates/    template.mpp — mẫu để ghi .mpp (xem templates/README.md)
```

## Bắt đầu nhanh

```powershell
# 1. Cài bridge .mpp (một lần): Maven + MPXJ + pymppwriter + template
powershell -ExecutionPolicy Bypass -File scripts\setup-bridge.ps1

# 2. Build
cargo build --release

# 3. Tạo dự án MEP mẫu (json + xml + mpp)
.\target\release\mpp-rs.exe demo -o out

# 4. Xem tiến độ
.\target\release\mpp-rs.exe schedule out\demo.tiendo.json
```

## Lệnh

| Lệnh | Việc |
| :--- | :--- |
| `mpp-rs info <file>` | Thông tin dự án, trạng thái bridge `.mpp` |
| `mpp-rs validate <file>` | Kiểm tra ID trùng, link thiếu, vòng lặp, cấp WBS |
| `mpp-rs schedule <file> [--json]` | Chạy CPM, in bảng + đường găng |
| `mpp-rs import <file.xml\|xlsx\|mpp> [-o out.json] [--sheet Name]` | Nhập MS Project XML / Excel / `.mpp` |
| `mpp-rs export <file> --format json\|xml\|mpp [-o out]` | Xuất dự án |
| `mpp-rs demo [-o <dir>]` | Sinh dự án mẫu + cả 3 định dạng |
| `mpp-rs bridge` | Kiểm tra Java bridge và Python bridge |

## Định dạng file

| Định dạng | Đọc | Ghi | Ghi chú |
| :--- | :---: | :---: | :--- |
| `.tiendo.json` (schema v2) | ✅ | ✅ | Tương thích bản web cũ |
| `.xml` (MSPDI) | ✅ | ✅ | MS Project / ProjectLibre mở trực tiếp |
| `.xlsx` / `.xlsm` / `.xls` (Excel) | ✅ calamine | — | Nhập từ bảng tính (xem docs/EXCEL-IMPORT.md) |
| `.mpp` (MPP14) | ✅ MPXJ | ✅ pymppwriter | Cần bridge (xem dưới) |

### Vì sao `.mpp` cần hai bridge khác nhau

`.mpp` là định dạng nhị phân độc quyền, **không có tài liệu công khai**, và không
đối xứng:

- **Đọc**: MPXJ (Java, Apache-2.0) là implementation tham chiếu, đọc được MPP8 →
  MPP14. Rust gọi `java-bridge/target/mpp-bridge.jar`.
- **Ghi**: MPXJ **không ghi được MPP** (writer đã bị bỏ từ lâu, mọi bản 5.x → 16.x
  đều chỉ có reader). Cách duy nhất bằng mã nguồn mở là `pymppwriter` (Python,
  MIT): nó giữ nguyên các stream view/table/bar-style từ một `template.mpp` do
  Microsoft Project bản quyền tạo ra, rồi ghi lại stream task/link/properties.
  Rust sinh spec JSON và gọi `python-bridge/write_mpp.py`.

Nếu chưa cài bridge, công cụ vẫn chạy đầy đủ với JSON và MSPDI XML — MS Project
mở file XML 1:1 và người dùng chỉ cần `Save As → .mpp`.

## Mô hình tính toán

- **Đơn vị thời gian**: chỉ số ngày làm việc (index 0 = ngày làm việc đầu tiên
  tính từ ngày bắt đầu dự án). Ngày nghỉ và ngày không làm việc bị loại khỏi
  trục thời gian, nên thời lượng theo ngày ổn định qua lễ/Tết.
- **Quan hệ**: FS, SS, FF, SF + lag (ngày làm việc).
- **Ràng buộc**: ASAP, ALAP, SNET, SNLT, FNET, FNLT, MSO.
- **Đầu ra**: ES/EF/LS/LF, total float, free float, đường găng, rollup dòng tổng.
- **Lịch**: tuần làm việc 7 ngày tuỳ chọn + danh sách ngày nghỉ.

Công thức dùng "finish độc quyền" (`EF = start + duration`) để milestone (duration
= 0) nối FS đúng ngữ nghĩa MS Project.

## Kiểm chứng

```powershell
cargo test
```

- 16 test `mpp-core`: lịch, holiday, CPM FS/SS/FF/SF, lag, float, vòng lặp,
  rollup summary (kể cả milestone cuối dự án), validate.
- 13 test `mpp-io`: parser XML, import/export MSPDI round-trip, duration/lag
  conversion, JSON schema v2, spec `.mpp`.
- Đã chạy thực tế trên dự án `.mpp` 480 KB (58 công việc, 52 liên kết):
  `.mpp → XML → CPM → JSON → .mpp` giữ nguyên 58/52, đúng ngày bắt đầu/kết thúc,
  đúng tên tiếng Việt (0 lệch Unicode).

## Giới hạn hiện tại

- Chưa có giao diện Gantt (mới ở mức CLI + file).
- Chưa san tải tài nguyên (resource leveling), chưa ghi baseline/timephased vào
  `.mpp` (pymppwriter chưa hỗ trợ).
- `.mpp` ghi ra phụ thuộc chất lượng `template.mpp`.
- Nhập `.mpp` lấy lịch cơ sở đầu tiên; lịch riêng từng task chưa map.
- Nhập Excel: ngày bắt đầu/kết thúc là **advisor only** (không tạo ràng buộc CPM cứng);
  độ dài từ công thức (duration) hoặc tính từ ngày nếu có cả start+end.
  Chi tiết: xem `docs/EXCEL-IMPORT.md`.

## Biến môi trường

| Biến | Ý nghĩa |
| :--- | :--- |
| `MPP_JAVA` | Đường dẫn `java.exe` |
| `MPP_BRIDGE_JAR` / `MPP_BRIDGE_LIB` | Vị trí bridge đọc `.mpp` |
| `MPP_PYTHON` | Đường dẫn `python.exe` |
| `MPP_WRITER_SCRIPT` | Vị trí `write_mpp.py` |
| `MPP_TEMPLATE` | File `template.mpp` khác |

## Đóng gói bộ cài QA

```powershell
# Bộ cài sạch: KHÔNG kèm template.mpp (bảo vệ dữ liệu dự án thật)
powershell -ExecutionPolicy Bypass -File scripts\make-dist.ps1

# Kèm template trống do MS Project bản quyền tạo, để QA test ghi .mpp
powershell -ExecutionPolicy Bypass -File scripts\make-dist.ps1 -TemplatePath "D:\qa\blank.mpp"
```

Kết quả: `dist\mpp-rs-<version>-win64.zip` + `SHA256SUMS.txt`.
QA đọc `docs/QA-CHECKLIST.md`, đối chiếu `docs/EXPECTED-RESULTS.md`, rồi chạy
`scripts\qa-smoke.cmd` (hoặc `scripts\qa-smoke.ps1`).
