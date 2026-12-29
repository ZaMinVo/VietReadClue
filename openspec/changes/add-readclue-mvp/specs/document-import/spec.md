## Purpose

Đưa văn bản tiếng Việt từ chữ dán, PDF hoặc ảnh vào app và cho người dùng sửa trước khi dùng để tạo câu hỏi.

## ADDED Requirements

### Requirement: Nhập từ ba nguồn
App SHALL nhận văn bản từ chữ dán, PDF có lớp chữ và ảnh, rồi hiện bản nháp để sửa trước khi lưu. Việc đọc file SHALL diễn ra trên máy.

#### Scenario: Ảnh chụp trang sách
- **GIVEN** một ảnh rõ có chữ tiếng Việt
- **WHEN** người dùng kéo ảnh vào app
- **THEN** app hiện chữ nhận dạng được cùng lời nhắc kiểm tra lại
- **AND** chưa lưu gì cho tới khi người dùng xác nhận

#### Scenario: Hủy khi đang nhận dạng
- **GIVEN** app đang nhận dạng một ảnh
- **WHEN** người dùng bấm Hủy
- **THEN** việc dừng trong 2 giây và không có văn bản mới

### Requirement: Từ chối file không dùng được
App SHALL nêu lý do cụ thể khi không nhập được file và SHALL NOT bị đóng đột ngột.

#### Scenario: File quá lớn
- **GIVEN** một file lớn hơn 10 MB
- **WHEN** người dùng chọn file
- **THEN** app báo giới hạn 10 MB và không đọc nội dung

#### Scenario: PDF là ảnh quét
- **GIVEN** một PDF không có lớp chữ
- **WHEN** người dùng mở file
- **THEN** app báo PDF không có chữ và gợi ý nhập ảnh của trang

#### Scenario: File hỏng hoặc có mật khẩu
- **GIVEN** một PDF hỏng hoặc bị khóa
- **WHEN** người dùng mở file
- **THEN** app báo đúng lý do và vẫn dùng tiếp được

### Requirement: Chuẩn hóa chữ tiếng Việt
App SHALL lưu văn bản ở dạng NFC và cảnh báo khi chữ có dấu hiệu sai bảng mã.

#### Scenario: Chữ tổ hợp
- **GIVEN** văn bản dán ở dạng NFD
- **WHEN** người dùng lưu
- **THEN** văn bản lưu giống hệt bản NFC của nó

#### Scenario: PDF dùng phông cũ
- **GIVEN** PDF lấy ra chữ sai bảng mã kiểu TCVN3 hoặc VNI
- **WHEN** app hiện bản nháp
- **THEN** app cảnh báo chữ có thể bị lỗi

### Requirement: Giới hạn độ dài bài đọc
App SHALL chỉ lưu bài dài từ 150 đến 1.500 từ, đếm theo khoảng trắng.

#### Scenario: Bài quá ngắn
- **GIVEN** bản nháp có 149 từ
- **WHEN** người dùng lưu
- **THEN** app không lưu, giữ nguyên bản nháp và nêu số từ hiện có cùng giới hạn
