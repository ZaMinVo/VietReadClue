## Purpose

Nói rõ cách viết số điện thoại nào phải che trước khi bài đọc rời khỏi máy, và số thường nào phải giữ để câu hỏi còn đúng nghĩa.

## ADDED Requirements

### Requirement: Che số điện thoại viết với nhiều dấu ngăn
App SHALL thay mọi chữ số của số điện thoại Việt Nam bằng `X` trước khi gửi, kể cả khi các nhóm từ 3 chữ số trở lên cách nhau bằng `/ , ; : | \ _ ~ * · •` có hoặc không có khoảng trắng, bằng một lần xuống dòng, bằng khoảng trắng Unicode hoặc ký tự ẩn.

#### Scenario: Dấu gạch chéo có khoảng trắng
- **GIVEN** bài có `Gọi 0912 / 345 / 678 nhé`
- **WHEN** app chuẩn bị gửi
- **THEN** phần gửi có `Gọi XXXX / XXX / XXX nhé` và số lượng đã che là 1

#### Scenario: Các dấu ngăn khác
- **GIVEN** lần lượt từng bài có `0912, 345, 678`, `0912 ,345 ,678`, `0912;345;678`, `0912:345:678`, `0912|345|678`, `0912\345\678`, `0912_345_678`, `0912~345~678`, `0912*345*678`, `0912·345·678`, `0912 • 345 • 678`
- **WHEN** app chuẩn bị gửi
- **THEN** mỗi bài không còn chữ số nào của số đó, dấu ngăn giữ nguyên và số lượng đã che là 1

#### Scenario: Trộn dấu ngăn
- **GIVEN** bài có `0912 / 345 678` hoặc `0912 , 345 / 678`
- **WHEN** app chuẩn bị gửi
- **THEN** mọi chữ số của số đó bị che

#### Scenario: Số cố định và mã nước
- **GIVEN** lần lượt từng bài có `024 / 3825 / 1234`, `+84 / 912 / 345 / 678`, `+84 912 / 345 / 678`
- **WHEN** app chuẩn bị gửi
- **THEN** mọi chữ số bị che, kể cả `84`

#### Scenario: Số bị ngắt dòng
- **GIVEN** bài có `0912 345`, xuống dòng, rồi `678`
- **WHEN** app chuẩn bị gửi
- **THEN** cả ba nhóm bị che và chỗ xuống dòng giữ nguyên

#### Scenario: Khoảng trắng Unicode và ký tự ẩn
- **GIVEN** các nhóm `0912`, `345`, `678` cách nhau bằng U+2003, U+200B hoặc U+00AD
- **WHEN** app chuẩn bị gửi
- **THEN** mọi chữ số bị che và ký tự ngăn giữ nguyên

#### Scenario: Hai số liền nhau
- **GIVEN** bài có `0912 / 345 / 678 / 0987 / 654 / 321`
- **WHEN** app chuẩn bị gửi
- **THEN** cả hai số bị che và số lượng đã che là 2

#### Scenario: Đứng sau một số thường
- **GIVEN** bài có `Năm 2026 / 0912 / 345 / 678`
- **WHEN** app chuẩn bị gửi
- **THEN** phần gửi có `Năm 2026 / XXXX / XXX / XXX`

### Requirement: Không che thêm số thường
Các dấu ngăn mới SHALL NOT làm app che ngày tháng, giờ, năm, tiền, tỉ số, số thập phân hay danh sách số không đúng dạng số điện thoại Việt Nam.

#### Scenario: Ngày, giờ và năm
- **GIVEN** bài có `05 / 09 / 2026`, `Từ 05 / 09 / 2026 đến 12 / 10 / 2026`, `08:30:00`, `08:30, 09:45, 10:15`, `Các năm 1945, 1954, 1975.` và `1945 / 1954 / 1975`
- **WHEN** app chuẩn bị gửi
- **THEN** các số này giữ nguyên và số lượng đã che là 0

#### Scenario: Tiền, số đo và tỉ số
- **GIVEN** bài có `Giá 12.000 / 15.000 / 18.000 đồng`, `0,375 / 0,125 / 0,5` và `Tỉ số 3 / 4`
- **WHEN** app chuẩn bị gửi
- **THEN** các số này giữ nguyên và số lượng đã che là 0

#### Scenario: Danh sách số
- **GIVEN** bài có `01, 02, 03, 04, 05`, `001, 002, 003, 004`, `100, 200, 300, 400`, `100 / 200 / 300`, `Phòng 101 / 102 / 103` và `Lớp 6 / 7 / 8 / 9`
- **WHEN** app chuẩn bị gửi
- **THEN** các số này giữ nguyên và số lượng đã che là 0

#### Scenario: Các năm nằm trên từng dòng
- **GIVEN** bài có `1945`, `1954`, `1975` mỗi số một dòng
- **WHEN** app chuẩn bị gửi
- **THEN** các số này giữ nguyên

#### Scenario: Gần giống nhưng thiếu chữ số hoặc sai đầu số
- **GIVEN** bài có `0912 / 345`, `0123 / 456 / 789` và `912 / 345 / 678`
- **WHEN** app chuẩn bị gửi
- **THEN** các số này giữ nguyên

### Requirement: Giữ kết quả che hiện có và vị trí căn cứ
App SHALL vẫn che mọi cách viết đang được che. Phần đã che SHALL có cùng số byte với bài gốc, và bản xem trước SHALL giống phần gửi đi.

#### Scenario: Cách viết đang được che
- **GIVEN** lần lượt từng bài có `0912 345 678`, `0912/345/678`, `(0912) 345 678`, `+84 (0) 912 345 678`, `0084 912 345 678`, `001204012345`
- **WHEN** app chuẩn bị gửi
- **THEN** mọi chữ số vẫn bị che

#### Scenario: Căn cứ đứng sau số bị che
- **GIVEN** bài có `0912 / 345 / 678`, sau đó là một câu có dấu tiếng Việt được dùng làm căn cứ
- **WHEN** app tạo câu hỏi
- **THEN** đoạn căn cứ tìm được khớp đúng câu đó trong bài gốc

#### Scenario: Xem trước
- **GIVEN** bài có `0912 / 345 / 678`
- **WHEN** người lớn xem trước nội dung gửi
- **THEN** bản xem trước hiện `XXXX / XXX / XXX` và ghi đã che 1 số
- **AND** bài lưu trên máy vẫn giữ số gốc

#### Scenario: Bài không có số
- **GIVEN** bài không có chữ số nào
- **WHEN** app chuẩn bị gửi
- **THEN** văn bản giữ nguyên và số lượng đã che là 0
