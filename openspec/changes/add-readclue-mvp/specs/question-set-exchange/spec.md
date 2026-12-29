## Purpose

Để người lớn duyệt từng câu hỏi, xuất thành file và để học sinh nhập file đó mà không cần tài khoản hay mạng.

## ADDED Requirements

### Requirement: Duyệt từng câu
App SHALL chỉ cho xuất khi mọi câu còn giữ trong bộ đã được người lớn duyệt. Câu bị từ chối SHALL NOT có trong file.

#### Scenario: Còn câu chưa duyệt
- **GIVEN** bộ có 4 câu đã duyệt và 1 câu chờ
- **WHEN** người lớn bấm Xuất
- **THEN** app không xuất và nói còn 1 câu

#### Scenario: Sửa câu đã duyệt
- **GIVEN** một câu đã duyệt
- **WHEN** người lớn sửa nội dung
- **THEN** câu trở lại trạng thái chờ duyệt

#### Scenario: Học sinh trên cùng máy
- **GIVEN** bộ do AI đám mây tạo chưa duyệt hết
- **WHEN** học sinh mở danh sách bài
- **THEN** bộ đó không xuất hiện

### Requirement: Nhập file an toàn
App SHALL kiểm mọi điều kiện của file trước khi lưu, và nhập trọn vẹn hoặc không nhập gì.

#### Scenario: File hợp lệ, không có mạng
- **GIVEN** máy học sinh không có mạng và không có tài khoản nào
- **WHEN** học sinh nhập file hợp lệ
- **THEN** bộ câu hỏi xuất hiện và làm được ngay

#### Scenario: Căn cứ bị sửa
- **GIVEN** file có đoạn căn cứ không khớp bài đọc
- **WHEN** học sinh nhập
- **THEN** app từ chối và không lưu phần nào

#### Scenario: Phiên bản mới hơn
- **GIVEN** file có phiên bản app chưa biết
- **WHEN** học sinh nhập
- **THEN** app báo cần bản mới hơn

#### Scenario: Nhập lại
- **GIVEN** bộ đã được nhập
- **WHEN** học sinh nhập lại đúng file đó
- **THEN** không có bản thứ hai và lịch sử làm bài giữ nguyên

### Requirement: Nhãn nguồn câu hỏi
App SHALL ghi rõ câu do AI tạo, và ghi "chưa duyệt" với câu chưa có người lớn duyệt.

#### Scenario: Câu tạo trên máy học sinh
- **GIVEN** bộ do mô hình trên máy tạo
- **WHEN** học sinh làm bài
- **THEN** mỗi câu có nhãn "AI tạo, chưa duyệt"
