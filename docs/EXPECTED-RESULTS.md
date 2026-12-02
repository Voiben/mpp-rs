# Kết quả kỳ vọng — mpp-rs 0.1.0

Mọi số liệu dưới đây lấy từ bản release chạy trên bộ dữ liệu mẫu đi kèm.
QA phải đối chiếu **đúng từng ô**, không chấp nhận sai lệch ngày/float.

---

## 1. Dự án mẫu `demo.tiendo.json`

### 1.1. Thông tin chung

| Chỉ tiêu | Giá trị |
| :--- | :--- |
| Tên dự án | `NTL108 — Tiến độ thi công MEP (mẫu)` |
| Ngày bắt đầu | `2026-12-01` (thứ Ba) |
| Ngày kết thúc | `2027-01-21` (thứ Năm) |
| Tổng thời gian | `44` ngày làm việc |
| Số công việc | `21` (gồm `5` dòng tổng) |
| Số liên kết | `17` |
| Lịch | Thứ 2 → Thứ 7 (`[1,2,3,4,5,6]`), nghỉ CN |
| Ngày nghỉ | `2027-01-01`, `2027-02-08` |
| Đường găng | `12` công việc |
| Lỗi cấu trúc | `0` |

### 1.2. Bảng tiến độ đầy đủ

Ký hiệu: `*` = công việc găng; `◆` = milestone. Ngày theo định dạng ISO.

| ID | WBS | Tên công việc | Dur | Bắt đầu | Kết thúc | Float | Găng |
| :--- | :--- | :--- | ---: | :--- | :--- | ---: | :---: |
| s0 | 1 | NTL108 — MEP | 44 | 2026-12-01 | 2027-01-21 | 0 | |
| s1 | 1.1 | 01. Chuẩn bị & Shop drawing | 10 | 2026-12-01 | 2026-12-11 | 0 | |
| 1.1 | 1.1.1 | Khảo sát hiện trường | 2 | 2026-12-01 | 2026-12-02 | 0 | * |
| 1.2 | 1.1.2 | Shop drawing HVAC | 5 | 2026-12-03 | 2026-12-08 | 0 | * |
| 1.3 | 1.1.3 | Shop drawing PCCC | 4 | 2026-12-04 | 2026-12-08 | 37 | |
| 1.4 | 1.1.4 | Phê duyệt shop drawing | 3 | 2026-12-09 | 2026-12-11 | 0 | * |
| s2 | 1.2 | 02. Cung cấp thiết bị | 14 | 2026-12-14 | 2026-12-29 | 0 | |
| 2.1 | 1.2.1 | Đặt hàng AHU/FCU | 10 | 2026-12-14 | 2026-12-24 | 0 | * |
| 2.2 | 1.2.2 | Sản xuất ống gió | 12 | 2026-12-16 | 2026-12-29 | 19 | |
| 2.3 | 1.2.3 | Giao thiết bị về công trường | 3 | 2026-12-25 | 2026-12-28 | 0 | * |
| s3 | 1.3 | 03. Thi công lắp đặt | 15 | 2026-12-29 | 2027-01-15 | 0 | |
| 3.1 | 1.3.1 | Lắp đặt giá treo | 4 | 2026-12-29 | 2027-01-02 | 0 | * |
| 3.2 | 1.3.2 | Lắp đặt ống gió | 10 | 2027-01-04 | 2027-01-14 | 0 | * |
| 3.3 | 1.3.3 | Lắp đặt AHU/FCU | 6 | 2027-01-07 | 2027-01-13 | 0 | * |
| 3.4 | 1.3.4 | Lắp đặt ống nước PCCC | 8 | 2027-01-06 | 2027-01-14 | 0 | * |
| 3.5 | 1.3.5 | Đi dây điện động lực | 7 | 2027-01-08 | 2027-01-15 | 4 | |
| s4 | 1.4 | 04. Thử nghiệm & Bàn giao | 6 | 2027-01-15 | 2027-01-21 | 0 | |
| 4.1 | 1.4.1 | Thử kín ống gió | 2 | 2027-01-15 | 2027-01-16 | 0 | * |
| 4.2 | 1.4.2 | Cân chỉnh lưu lượng gió | 3 | 2027-01-18 | 2027-01-20 | 0 | * |
| 4.3 | 1.4.3 | Thử nghiệm PCCC | 2 | 2027-01-15 | 2027-01-16 | 3 | |
| 4.4 | 1.4.4 | Nghiệm thu bàn giao | 1 | 2027-01-21 | 2027-01-21 | 0 | * |

### 1.3. Đường găng (12 công việc, đúng thứ tự)

```
Khảo sát hiện trường
→ Shop drawing HVAC
→ Phê duyệt shop drawing
→ Đặt hàng AHU/FCU
→ Giao thiết bị về công trường
→ Lắp đặt giá treo
→ Lắp đặt ống gió
→ Lắp đặt ống nước PCCC
→ Lắp đặt AHU/FCU
→ Thử kín ống gió
→ Cân chỉnh lưu lượng gió
→ Nghiệm thu bàn giao
```

### 1.4. `schedule --json`

```json
{
  "tasks": 21,
  "project_duration": 44,
  "project_start": "2026-12-01",
  "project_finish": "2027-01-21",
  "critical_path": 12,
  "has_cycle": false
}
```

(Kiểm tra bằng `ConvertFrom-Json`; tên trường là `snake_case`.)

---

## 2. Dự án tối giản `samples/minimal.json`

Dùng để kiểm tra CPM cơ bản và **milestone ở cuối dự án**.

| Chỉ tiêu | Giá trị |
| :--- | :--- |
| Ngày bắt đầu | `2026-12-01` |
| Ngày kết thúc | `2026-12-09` |
| Tổng thời gian | `7` ngày làm việc |
| Lịch | Thứ 2 → Thứ 6 |

| ID | Tên | Dur | Bắt đầu | Kết thúc | Float | Găng |
| :--- | :--- | ---: | :--- | :--- | ---: | :---: |
| t1 | Việc A | 2 | 2026-12-01 | 2026-12-02 | 0 | * |
| t2 | Việc B (FS+1) | 3 | 2026-12-04 | 2026-12-08 | 0 | * |
| t3 | Mốc hoàn thành | 0 | 2026-12-09 | 2026-12-09 | 0 | ◆ |

Giải thích: `t1` kết thúc 02/12; `lag=1` là ngày 03/12; `t2` chạy 04/12,
07/12, 08/12; milestone `t3` rơi vào ngày làm việc kế tiếp 09/12. Ngày kết thúc
dự án **phải là 09/12**, không phải 08/12.

---

## 3. File MSPDI XML (`demo.xml`)

| Kiểm tra | Giá trị |
| :--- | :--- |
| Thẻ `<Task>` | `22` (1 dòng gốc UID `0` + 21 công việc) |
| `<FinishDate>` | `2027-01-21T17:00:00` |
| `<StartDate>` | `2026-12-01T08:00:00` |
| `<MinutesPerDay>` | `480` |
| `<LinkLag>` | đơn vị 1/10 phút (ví dụ lag 1 ngày = `4800`) |
| Import lại | 21 công việc, 17 liên kết |

---

## 4. File `.mpp`

| Kiểm tra | Giá trị |
| :--- | :--- |
| 8 byte đầu | `D0 CF 11 E0 A1 B1 1A E1` (OLE2/CFB) |
| Kích thước `demo.mpp` | ~256–300 KB (phụ thuộc template) |
| Đọc lại bằng `mpp-rs import` | 21 công việc, 17 liên kết |
| Mở bằng MS Project | Không repair; đủ dòng, đúng ngày, đúng tên tiếng Việt |

Kích thước chính xác **không** phải tiêu chí; chỉ yêu cầu > 100 KB và mở được.

---

## 5. Ca lỗi (phải bị từ chối)

| File | Mã thoát | Mã lỗi trong output | Nội dung |
| :--- | ---: | :--- | :--- |
| `samples/bad-cycle.json` | 2 | `link-cycle` | A → B → C → A |
| `samples/bad-missing-link.json` | 2 | `link-missing` | Tiền nhiệm `ghost` không tồn tại |
| `samples/bad-dup-id.json` | 2 | `task-id-dup` | Hai công việc cùng ID `dup` |
| `qa-out/not-a-project.txt` | 1 | `không hỗ trợ` | Định dạng `.txt` |

---

## 6. Sai lệch được phép

- Độ dài dòng, khoảng trắng, màu console: không tính.
- Kích thước file `.mpp` thay đổi theo template/pymppwriter: không tính, miễn
  > 100 KB và MS Project mở được.
- Thứ tự hiển thị cột trong MS Project: không tính.
- Ngày hiển thị theo định dạng `dd/MM/yyyy` trong MS Project: quy đổi tương
  đương, không tính là lỗi.
