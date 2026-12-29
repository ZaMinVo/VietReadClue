# Chính sách bảo mật

## Secrets

- Không đưa khóa, token, mật khẩu, chứng chỉ vào mã, log, cấu hình, fixture hay tham số tiến trình.
- Khóa API của người dùng lưu trong Keychain của macOS, không lưu vào file hay cơ sở dữ liệu.
- CI: dùng GitHub Actions secrets, chỉ cấp cho job cần dùng.
- Không chạy mã từ PR của fork với quyền truy cập secrets (không dùng `pull_request_target` để checkout mã PR).
- Lỡ commit secret: thu hồi và cấp lại ngay. Xóa khỏi lịch sử không thay cho thu hồi.

## Dữ liệu học sinh

- Người dùng là trẻ em. Không commit dữ liệu học sinh thật; fixture phải tự soạn hoặc đã ẩn danh.
- Không log nội dung bài đọc, bài làm hay danh tính học sinh.
- Dữ liệu nằm trên máy. Màn hình học sinh không gọi AI đám mây.
- Chỉ gửi văn bản cho hãng AI trong khu người lớn, sau khi xem trước và đồng ý. Che số chỉ là lớp phụ, không bắt được hết và không che tên hay địa chỉ.

## Dữ liệu không tin cậy

- Văn bản nhập, PDF, ảnh, file `.readclue` và đầu ra của mô hình đều không tin: kiểm trước khi lưu, không chạy gì trong đó.

## Thư viện

- Chỉ dùng thư viện đã duyệt; luôn commit `Cargo.lock`; CI chạy `--locked`, `cargo deny check` và `cargo audit`.
- Công cụ phát triển chạy bằng npm phải ghim bản, có lockfile và cài bằng `npm ci --ignore-scripts`.

## Báo lỗ hổng

Không mở issue hay PR công khai mô tả lỗ hổng. Báo riêng qua GitHub: tab **Security** > **Report a vulnerability** (https://github.com/ZaMinVo/VietReadClue/security/advisories/new).
