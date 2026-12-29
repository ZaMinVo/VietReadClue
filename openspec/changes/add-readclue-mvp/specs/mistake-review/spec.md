## Purpose

Cho học sinh gặp lại các câu đã làm sai theo lịch giãn dần để kiểm tra đã hiểu hay chưa.

## ADDED Requirements

### Requirement: Lịch ôn câu sai
App SHALL đưa câu sai vào danh sách ôn và hỏi lại sau 1, 3 rồi 7 ngày, tính từ ngày trả lời gần nhất. Đúng cả ba lần liên tiếp thì câu rời danh sách; sai thì về bước đầu.

#### Scenario: Đúng ba lần
- **GIVEN** một câu sai ngày 1
- **WHEN** học sinh trả lời đúng vào ngày 2, ngày 5 và ngày 12
- **THEN** câu rời danh sách ôn

#### Scenario: Sai ở lần thứ hai
- **GIVEN** một câu đang ở bước 3 ngày
- **WHEN** học sinh trả lời sai
- **THEN** câu được hẹn lại sau 1 ngày ở bước đầu

#### Scenario: Ôn muộn
- **GIVEN** một câu đã quá hẹn 10 ngày
- **WHEN** học sinh mở phần ôn
- **THEN** câu vẫn chờ ở đúng bước cũ

### Requirement: Đảo phương án
Khi hỏi lại, app SHALL đổi thứ tự phương án so với lần trước và vẫn chấm đúng.

#### Scenario: Hỏi lại
- **GIVEN** một câu đến hạn ôn
- **WHEN** câu được hiện
- **THEN** thứ tự phương án khác lần trước và đáp án đúng không đổi nội dung
