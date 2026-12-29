## Purpose

Giữ bài làm của học sinh trên máy, để học sinh tự xem, xuất và xóa, và không theo dõi người dùng.

## ADDED Requirements

### Requirement: Dữ liệu ở lại trên máy
App SHALL lưu bài làm chỉ trên máy và SHALL NOT gửi số liệu sử dụng. App chỉ gọi mạng khi người lớn dùng AI đám mây hoặc khi người dùng đồng ý tải mô hình.

#### Scenario: Học sinh làm bài
- **GIVEN** máy có mạng, chưa ai đăng nhập AI
- **WHEN** học sinh làm bài, ôn tập và xem thống kê
- **THEN** app không mở kết nối mạng nào

### Requirement: Xuất và xóa bài làm
Học sinh SHALL xuất được bài làm ra file đọc được và xóa được toàn bộ sau khi xác nhận.

#### Scenario: Xóa
- **GIVEN** đã có lịch sử làm bài
- **WHEN** học sinh xác nhận xóa
- **THEN** lịch sử, lịch ôn, báo cáo và thống kê trống, bài kèm sẵn vẫn còn

#### Scenario: Xuất
- **GIVEN** đã có lịch sử làm bài
- **WHEN** học sinh xuất
- **THEN** file có mọi lần trả lời và không có khóa hay thông tin tài khoản AI

### Requirement: Không mất bài khi app dừng đột ngột
Câu trả lời đã được chấm SHALL còn sau khi app bị đóng đột ngột.

#### Scenario: App bị tắt
- **GIVEN** học sinh vừa thấy kết quả một câu
- **WHEN** app bị buộc đóng rồi mở lại
- **THEN** câu trả lời đó vẫn còn
