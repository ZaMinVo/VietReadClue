## Purpose

Để học sinh làm câu hỏi đọc hiểu, thấy ngay đoạn làm căn cứ và nhận câu ở mức phù hợp với kết quả gần đây.

## ADDED Requirements

### Requirement: Có bài ngay khi mở
App SHALL có bài kèm sẵn đã được giáo viên duyệt và SHALL làm được bài khi không có mạng, tài khoản hay mô hình.

#### Scenario: Mở lần đầu
- **GIVEN** app vừa cài, không có mạng
- **WHEN** học sinh mở app
- **THEN** học sinh chọn và làm được một bài kèm sẵn

### Requirement: Trả lời và xem căn cứ
Sau khi học sinh trả lời, app SHALL hiện đúng hay sai, đáp án, giải thích và bôi đoạn căn cứ. Trước đó app SHALL NOT lộ đáp án.

#### Scenario: Trả lời sai
- **GIVEN** một câu chưa trả lời
- **WHEN** học sinh chọn phương án sai
- **THEN** app hiện đáp án đúng, giải thích và cuộn tới đoạn căn cứ được bôi

#### Scenario: Chữ được bôi
- **GIVEN** bài có dấu tiếng Việt và nhiều dòng
- **WHEN** app bôi căn cứ
- **THEN** phần chữ được bôi giống hệt trích dẫn đã lưu

#### Scenario: Trả lời hai lần
- **GIVEN** một câu đã trả lời trong lượt này
- **WHEN** học sinh chọn lại
- **THEN** kết quả lần đầu không đổi

### Requirement: Đổi mức theo kết quả
Với 5 câu trả lời lần đầu gần nhất ở mức hiện tại kể từ lần đổi mức trước, app SHALL tăng một mức khi đúng từ 80%, giảm một mức khi đúng dưới 50%, còn lại giữ nguyên.

#### Scenario: Tăng mức
- **GIVEN** học sinh ở Nhận biết và đúng 4 trong 5 câu
- **WHEN** app tính mức
- **THEN** mức là Thông hiểu

#### Scenario: Chưa đủ câu
- **GIVEN** mới có 4 câu ở mức hiện tại
- **WHEN** app tính mức
- **THEN** mức không đổi

#### Scenario: Cùng lịch sử
- **GIVEN** hai máy có cùng lịch sử làm bài
- **WHEN** cả hai tính mức
- **THEN** kết quả giống nhau

#### Scenario: Bộ thiếu câu ở mức cần
- **GIVEN** bộ không còn câu ở mức hiện tại
- **WHEN** học sinh bắt đầu lượt mới
- **THEN** app dùng câu ở mức gần nhất

### Requirement: Báo câu sai
App SHALL cho báo một câu là sai kèm lý do và chỉ lưu báo cáo trên máy.

#### Scenario: Báo sai
- **GIVEN** học sinh vừa trả lời một câu
- **WHEN** học sinh báo câu có hai đáp án đúng
- **THEN** app lưu báo cáo, ngừng hỏi lại câu đó và không gửi gì ra ngoài

### Requirement: Dùng được với bộ gõ và bàn phím
Ô nhập chữ SHALL nhận đúng chữ tiếng Việt từ bộ gõ, và luồng làm bài SHALL dùng được chỉ bằng bàn phím.

#### Scenario: Gõ Telex
- **GIVEN** bộ gõ Telex của macOS đang bật
- **WHEN** người dùng gõ "nguwowif ddocj"
- **THEN** ô nhập có "người đọc"
