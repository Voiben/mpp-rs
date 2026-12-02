# templates/

`template.mpp` là file mẫu để **ghi** `.mpp`.

## Vì sao cần template

Định dạng `.mpp` là OLE2 compound document không có tài liệu công khai. Một file
Project hợp lệ phải chứa ~170 KB định nghĩa view, bảng, filter, bar style... mà
Microsoft Project yêu cầu. `pymppwriter` không dựng lại phần đó: nó **giữ nguyên
mọi stream không hiểu** từ template và chỉ ghi lại stream task / link / project
properties, dùng chính record trong template làm prototype.

## Lấy template hợp lệ

Cách chuẩn (khuyến nghị):

1. Mở **Microsoft Project bản quyền của bạn**.
2. `File → New → Blank Project`.
3. Tạo 3 dòng: `Task 1`, `Task 2` (indent 1 cấp), `Task 3` (link FS từ Task 2).
4. `File → Save As → template.mpp` rồi chép vào thư mục này.

Cách nhanh: dùng chính một file `.mpp` do Project của bạn tạo (script setup tự
chọn file nhỏ nhất trong Documents/Downloads). File mẫu chỉ cung cấp cấu trúc
record; nội dung task được ghi lại hoàn toàn.

## Lưu ý

- Không commit file này lên git nếu chứa dữ liệu dự án thật.
- Đổi template: đặt biến môi trường `MPP_TEMPLATE` hoặc chạy
  `scripts\setup-bridge.ps1 -TemplatePath <file.mpp>`.
- Nếu template hỏng, `mpp-rs export --format mpp` sẽ báo lỗi và không tạo file.
