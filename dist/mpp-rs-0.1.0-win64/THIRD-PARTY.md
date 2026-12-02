# Thành phần bên thứ ba

Bộ cài `mpp-rs` dùng các thư viện mã nguồn mở sau. Giấy phép ghi theo khai báo
của upstream tại thời điểm đóng gói; **đối chiếu lại giấy phép gốc trước khi
phân phối ra ngoài tổ chức**.

## 1. Bridge đọc `.mpp` (Java, `java-bridge/lib`)

| Thư viện | Phiên bản | Giấy phép (upstream) |
| :--- | :--- | :--- |
| MPXJ | 16.11.0 | Apache-2.0 |
| Apache POI | 5.5.1 | Apache-2.0 |
| Apache Commons Codec | 1.20.0 | Apache-2.0 |
| Apache Commons Collections4 | 4.5.0 | Apache-2.0 |
| Apache Commons IO | 2.21.0 | Apache-2.0 |
| Apache Commons Lang3 | 3.18.0 | Apache-2.0 |
| Apache Commons Logging | 1.2 | Apache-2.0 |
| Apache Commons Math3 | 3.6.1 | Apache-2.0 |
| Jackcess | 4.0.10 | Apache-2.0 |
| Jackson (annotations/core/databind) | 2.22 / 2.22.4 | Apache-2.0 |
| JAXB API / Runtime | 3.0.1 / 3.0.2 | EPL-2.0 / Eclipse Distribution License |
| Jakarta Activation | 2.0.1 | EPL-2.0 |
| istack-commons-runtime | 4.0.1 | Eclipse Distribution License |
| txw2 | 3.0.2 | Eclipse Distribution License |
| JGoodies Binding / Common | 2.13.0 / 1.8.1 | BSD |
| jsoup | 1.23.2 | MIT |
| Log4j API | 2.24.3 | Apache-2.0 |
| rtfparserkit | 1.16.0 | LGPL-2.1 (không sửa đổi) |
| SparseBitSet | 1.3 | Apache-2.0 |
| SQLite JDBC | 3.51.2.0 | Apache-2.0 |

Các file JAR được giữ nguyên, không chỉnh sửa. Khi phân phối ngoài tổ chức, cần
kèm thông báo bản quyền/giấy phép tương ứng của từng dự án.

## 2. Bridge ghi `.mpp` (Python)

| Gói | Phiên bản | Giấy phép |
| :--- | :--- | :--- |
| pymppwriter | 0.4.3 | MIT |
| olefile | 0.47 | BSD-2-Clause |

Wheel offline nằm trong `vendor/`; cài bằng `pip install --no-index`.

## 3. Rust crates

| Crate | Giấy phép |
| :--- | :--- |
| serde, serde_json | MIT hoặc Apache-2.0 |
| anyhow | MIT hoặc Apache-2.0 |

## 4. Công cụ phát triển (không kèm trong bộ cài)

- Rust toolchain (`rustc`, `cargo`) — MIT/Apache-2.0.
- Apache Maven — Apache-2.0 (chỉ cần khi build lại bridge đọc).
- Microsoft Project — phần mềm thương mại, **không** kèm theo; chỉ dùng để tạo
  template `.mpp` và kiểm tra file xuất ra.
