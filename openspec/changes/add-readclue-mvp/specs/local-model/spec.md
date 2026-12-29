## Purpose

Cho phép tạo câu hỏi không cần mạng bằng mô hình chạy trên máy, hoàn toàn tùy chọn và chỉ khi mô hình đạt bài đo chất lượng.

## ADDED Requirements

### Requirement: Tải khi được đồng ý
App SHALL NOT tự tải mô hình. Trước khi tải, app SHALL nêu dung lượng, chỗ trống cần có và hỏi đồng ý. File tải về SHALL đúng mã kiểm trước khi dùng.

#### Scenario: Không tải
- **GIVEN** người dùng từ chối tải
- **WHEN** họ dùng app
- **THEN** mọi phần làm bài, nhập file và ôn tập vẫn chạy

#### Scenario: Hủy khi đang tải
- **GIVEN** đang tải
- **WHEN** người dùng bấm Hủy
- **THEN** việc tải dừng và phần dở bị xóa

#### Scenario: File sai mã kiểm
- **GIVEN** file tải xong khác mã kiểm đã ghim
- **WHEN** app kiểm tra
- **THEN** app xóa file và báo lỗi

### Requirement: Tạo câu khi không có mạng
Khi mô hình đã tải, app SHALL tạo được câu hỏi khi tắt mạng, với cùng bộ lọc như AI đám mây.

#### Scenario: Tắt Wi-Fi
- **GIVEN** mô hình đã tải và máy không có mạng
- **WHEN** người dùng tạo câu hỏi
- **THEN** các câu trả về đã qua lọc và có nhãn chưa duyệt

#### Scenario: Thiếu bộ nhớ
- **GIVEN** máy không đủ bộ nhớ cho mô hình
- **WHEN** người dùng tạo câu hỏi
- **THEN** app báo thiếu bộ nhớ và không bị đóng

### Requirement: Không đạt thì không phát hành
Bản phát hành SHALL chỉ bật mô hình trên máy khi biên bản đo đạt mọi ngưỡng trong kế hoạch.

#### Scenario: Bản không có mô hình
- **GIVEN** mô hình không đạt bài đo
- **WHEN** người dùng mở phần AI
- **THEN** không có nút tải mô hình
