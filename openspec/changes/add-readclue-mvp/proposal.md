## Why

Học sinh lớp 6–9 cần luyện đọc hiểu trên văn bản mới, còn soạn câu hỏi cho từng văn bản thì tốn công. ReadClue để người lớn dùng AI tạo câu hỏi, duyệt rồi gửi cho học sinh; học sinh làm bài không cần tài khoản, thấy đoạn làm căn cứ và ôn lại câu sai.

## What Changes

- App desktop mới cho Mac Apple Silicon (đề xuất Rust + egui, chờ chốt ở ADR-0001).
- Nhập văn bản: dán, PDF có lớp chữ, ảnh (nhận dạng trên máy), cho sửa trước khi dùng.
- Người lớn tạo câu hỏi qua AI đã đăng nhập, duyệt từng câu, xuất file `.readclue`.
- Học sinh làm bài kèm sẵn hoặc file nhận được, xem căn cứ, ôn câu sai, xem thống kê.
- Gemma 4 E4B: hoãn (ADR-0008); spec `local-model` giữ lại để tham chiếu, không triển khai trong đợt này.
- Không làm: tự luận, đề thi thử, lớp học, bảng điểm nhiều người, tài khoản, đồng bộ, Windows, điện thoại, chat gia sư.

## Capabilities

### New Capabilities

- `document-import`: đưa văn bản vào app và sửa trước khi dùng.
- `quiz-generation`: tạo câu hỏi bằng AI và lọc câu lỗi.
- `question-set-exchange`: người lớn duyệt, xuất; học sinh nhập bộ câu hỏi.
- `reading-practice`: làm bài, bôi căn cứ, đổi mức câu hỏi.
- `mistake-review`: ôn câu sai theo lịch 1, 3, 7 ngày.
- `learning-analytics`: tỉ lệ đúng theo mức và loại câu.
- `harness-access`: người lớn kết nối AI, đồng ý gửi, ngắt kết nối.
- `local-model`: tải, dùng, xóa mô hình trên máy.
- `student-data`: lưu trên máy, xem, xuất, xóa; không theo dõi.

### Modified Capabilities

Không có.

## Impact

- Repo mới, chưa có mã. Chưa có repo GitHub.
- Phụ thuộc mới: xem mục "Thư viện và giấy phép" trong `design.md`, duyệt ở cổng 1.
- Hệ thống ngoài: CLI Claude Code và Codex do người dùng cài, API của hãng AI, nơi tải mô hình, chợ V-Eco.
- Bản Spec 49 yêu cầu P0 chưa có nội dung. Change này chỉ phủ luồng lõi của proposal và phải đối chiếu lại khi nhận Spec.
