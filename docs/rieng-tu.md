# Quyền riêng tư

## Dữ liệu nằm ở đâu

Bài đọc, câu hỏi, bài làm và báo cáo câu sai lưu tại
`~/Library/Application Support/ReadClue/readclue.db` trên máy này. App không có máy chủ riêng, không có tài khoản học sinh.

Muốn xóa toàn bộ, kể cả bài đã nhập: thoát app rồi xóa thư mục `ReadClue` nói trên.
Khóa API nằm trong Keychain, không nằm trong thư mục đó: xóa trong app bằng **Xóa khóa**.
Tệp bạn đã xuất ra chỗ khác cũng phải xóa riêng.

## Khi nào bài đọc rời máy

Chỉ khi người lớn tạo câu hỏi bằng AI, sau khi xem trước và đồng ý. Nội dung bài đọc được gửi tới:

- **Claude Code** hoặc **Khóa API Anthropic**: Anthropic.
- **Codex**: OpenAI.

Dữ liệu bên nhận giữ bao lâu tùy điều khoản của họ và gói của bạn. Với khóa API, app ghi rõ thời hạn trong màn đồng ý.

App che số điện thoại và số định danh trước khi gửi. Đây chỉ là lớp phụ: **không che tên, địa chỉ** và có thể sót số.
Đừng gửi bài có thông tin về một người thật, nhất là trẻ em.

Trong khu người lớn, app còn chạy Claude Code hoặc Codex để xem phiên bản, trạng thái đăng nhập và để
đăng nhập. Các công cụ này có thể tự kết nối tới hãng của chúng.

## Đã kiểm đến đâu

Test tự động chạy lõi trong sandbox và không thấy luồng làm bài của học sinh mở kết nối mạng.
Chưa theo dõi mạng của app thật có cửa sổ. Chi tiết: [qa/privacy.md](qa/privacy.md).
