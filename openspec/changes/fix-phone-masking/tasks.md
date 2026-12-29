Chỉ bắt đầu sau khi ZaMin duyệt đặc tả. Test viết theo Scenario, do người kiểm thử viết; người viết mã không sửa test đó. "Kiểm chung" là các lệnh cargo trong `AGENTS.md`.

## 1. Test

- [x] 1.1 Bảo: test bảng cho mọi ví dụ phải che, phải giữ và đang được che, kèm kiểm số byte. File: `crates/rc-ai/tests/`. Đạt: ví dụ dùng dấu ngăn mới đỏ đúng lý do; ví dụ phải giữ và đang được che đã xanh
- [x] 1.2 Bảo: test căn cứ sau số bị che (`crates/rc-ai/tests/pipeline.rs`) và bản xem trước (`crates/rc-service/tests/`)

## 2. Mã

- [x] 2.1 Hùng: thêm luật dấu ngăn mới và bỏ qua ký tự ẩn. File: `crates/rc-ai/src/mask.rs`. Đạt: test nhóm 1 xanh, test cũ của `mask` không sửa mà vẫn xanh

## 3. Kiểm cuối

- [x] 3.1 Bảo: kiểm chung, `openspec validate --all --strict`, chạy hàm che trên 10 bài trong `content/sets/` và xác nhận không che nhầm số nào
