# Hướng dẫn sử dụng

App có bốn mục: **Đọc & Làm bài**, **Ôn tập & Tiến độ**, **Nhập bài**, **Khu người lớn**.

## Học sinh

1. Mở mục **Đọc & Làm bài** và chọn một bài. Có sẵn 10 bài.
2. Đọc, chọn phương án rồi bấm **Trả lời**. App cho biết đúng sai, giải thích và đoạn căn cứ trong bài.
3. Sau khi trả lời, thấy câu hỏi sai thì bấm **Báo câu sai**, chọn lý do rồi **Gửi báo cáo**. Báo cáo chỉ lưu trên máy.
4. Câu làm sai được hẹn ôn lại. Khi đến hạn, vào mục **Ôn tập & Tiến độ** và bấm **Bắt đầu ôn tập**.
   Mục này cũng có thống kê.

## Người lớn

### Nhập bài đọc

Ở mục **Nhập bài**, chọn một trong các cách:

- Dán văn bản vào ô **Nội dung văn bản**, điền tiêu đề.
- Đang ở mục này, kéo thả tệp PDF hoặc ảnh PNG/JPG vào cửa sổ.
- Gõ đường dẫn tệp rồi bấm **Nhập từ tệp**.

Đang có bản nháp thì app hỏi trước khi ghi đè. Tệp tối đa 10 MB. PDF chỉ đọc được khi có lớp chữ:
trang chụp hoặc quét thì xuất thành ảnh rồi nhập. Đọc lại và sửa lỗi chữ lấy từ ảnh hay PDF.
Bài phải dài 150–1500 từ mới lưu được. Xong thì bấm **Lưu bài đọc**.

### Tạo câu hỏi bằng AI

Phần này cần mạng và tài khoản của bạn. Lượt tạo câu hỏi tính vào gói hoặc khóa API của bạn.

1. Vào **Khu người lớn**, đánh dấu ô xác nhận từ 18 tuổi trở lên, bấm **Vào khu người lớn**.
2. Chọn công cụ:
   - **Claude Code**: cài bản 2.1.358 trở lên.
   - **Codex**: cài đúng bản 0.180.0.
   - **Khóa API Anthropic**: dán khóa rồi bấm **Lưu khóa**. Khóa nằm trong Keychain của macOS.

   Cài xong thì bấm **Làm mới**. Với Claude Code và Codex, chưa đăng nhập thì bấm **Đăng nhập**.

   App không tìm theo `PATH`. Nó chỉ tìm `claude` và `codex` trong `~/.local/bin`, `~/.claude/local`,
   `~/.npm-global/bin`, `/opt/homebrew/bin` và `/usr/local/bin`. Cài ở chỗ khác (ví dụ qua nvm)
   thì app báo **Chưa cài đặt**.
3. Chọn bài, mức độ, bấm **Xem trước nội dung gửi**, đọc kỹ, đánh dấu ô đồng ý, rồi bấm
   **Ghi nhận đồng ý**.
4. Bấm **Tạo câu hỏi**.

### Duyệt và chia sẻ

Bấm **Mở duyệt**, rồi với từng câu chọn **Duyệt**, **Sửa** hoặc **Bỏ**. Màn duyệt chưa hiện bài đọc và đoạn căn cứ,
nên hãy mở bản gốc của bạn để đối chiếu. **Sửa** chỉ đổi được câu hỏi và lời giải thích, không đổi
được phương án hay đáp án: đáp án sai thì **Bỏ**. Khi không còn câu chờ duyệt và có ít nhất một câu đã
duyệt thì bấm **Xuất file .readclue**.

Máy khác nhận tệp ở mục **Nhập bài**, ô **Nhập bộ câu hỏi (.readclue)**.

## Dữ liệu

Ở mục **Ôn tập & Tiến độ** có **Xuất dữ liệu** (bài làm, lịch ôn, báo cáo câu sai) và
**Xóa dữ liệu học sinh** (xóa các mục đó, giữ bài đọc và câu hỏi). Xóa thì không lấy lại được.
