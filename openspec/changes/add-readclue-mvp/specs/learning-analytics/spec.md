## Purpose

Cho học sinh thấy mình đang làm tốt hay yếu ở mức và loại câu nào, chỉ khi có đủ dữ liệu.

## ADDED Requirements

### Requirement: Tỉ lệ đúng theo mức và loại
App SHALL hiện tỉ lệ đúng theo từng mức và từng loại câu, chỉ tính lần trả lời đầu tiên của mỗi câu. Nhóm có dưới 10 câu trả lời SHALL ghi "chưa đủ dữ liệu".

#### Scenario: Chưa đủ
- **GIVEN** 9 câu suy luận đã trả lời
- **WHEN** học sinh mở thống kê
- **THEN** dòng suy luận ghi "chưa đủ dữ liệu", không có phần trăm

#### Scenario: Đủ dữ liệu
- **GIVEN** 10 câu chi tiết, đúng 7
- **WHEN** học sinh mở thống kê
- **THEN** dòng chi tiết ghi 7/10

#### Scenario: Ôn lại không làm đổi tỉ lệ
- **GIVEN** một tỉ lệ đã hiện
- **WHEN** học sinh trả lời đúng một câu ôn
- **THEN** tỉ lệ đó không đổi
