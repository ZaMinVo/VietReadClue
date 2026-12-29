## Purpose

Để người lớn dùng tài khoản AI của chính mình tạo câu hỏi, với sự đồng ý rõ ràng trước khi bài đọc rời khỏi máy.

## ADDED Requirements

### Requirement: Chỉ trong khu người lớn
Kết nối AI, tạo câu bằng AI đám mây, duyệt và xuất SHALL chỉ có trong khu người lớn. Vào khu này phải tự xác nhận từ 18 tuổi, mỗi lần mở app. Màn hình học sinh SHALL NOT dùng tài khoản đám mây đã đăng nhập.

#### Scenario: Học sinh trên máy đã đăng nhập
- **GIVEN** người lớn đã đăng nhập AI rồi đóng app
- **WHEN** học sinh mở app
- **THEN** không có chức năng nào gọi AI đám mây

### Requirement: Không giữ thông tin đăng nhập của CLI
Đăng nhập Claude Code và Codex SHALL diễn ra trong quy trình của chính hãng. App SHALL NOT nhận, lưu hay ghi lại mật khẩu hoặc token của các CLI đó.

#### Scenario: Đăng nhập Claude Code
- **GIVEN** CLI đã cài nhưng chưa đăng nhập
- **WHEN** người lớn bấm Kết nối
- **THEN** app mở Terminal chạy lệnh đăng nhập của CLI và chờ trạng thái

#### Scenario: Chưa cài CLI
- **GIVEN** máy không có CLI
- **WHEN** người lớn chọn engine đó
- **THEN** app chỉ cách cài của hãng và không tự cài

#### Scenario: Không đọc được trạng thái
- **GIVEN** CLI không trả lời trong thời hạn
- **WHEN** app kiểm tra
- **THEN** app ghi "chưa rõ", không ghi đã đăng nhập hay đã đăng xuất

### Requirement: Đồng ý trước khi gửi
App SHALL hỏi đồng ý cho từng nhà cung cấp trước lần gửi đầu và cho xem đúng phần chữ sẽ gửi. Chưa đồng ý thì SHALL NOT gửi.

#### Scenario: Chưa đồng ý
- **GIVEN** đã đăng nhập nhưng chưa đồng ý
- **WHEN** người lớn bấm Tạo câu hỏi
- **THEN** app hỏi đồng ý và chưa có dữ liệu nào rời máy

#### Scenario: Rút đồng ý
- **GIVEN** đã đồng ý trước đó
- **WHEN** người lớn rút lại
- **THEN** lần tạo kế tiếp phải hỏi lại

### Requirement: Chỉ gửi bài đọc đã che số
Dữ liệu gửi đi SHALL chỉ gồm chỉ dẫn, bài đọc và câu hỏi đang kiểm. Số điện thoại và số căn cước SHALL được che. Tên file, tên và bài làm của học sinh SHALL NOT được gửi.

#### Scenario: Bài có số điện thoại
- **GIVEN** bài có một số điện thoại 10 chữ số
- **WHEN** app chuẩn bị gửi
- **THEN** phần gửi không chứa số đó và đoạn căn cứ vẫn khớp bài gốc

### Requirement: Khóa API trong kho khóa
Khóa API SHALL chỉ được lưu trong kho khóa của hệ điều hành và SHALL NOT xuất hiện trong log, thông báo lỗi hay file xuất.

#### Scenario: Khóa sai
- **GIVEN** người lớn dán khóa không hợp lệ
- **WHEN** hãng từ chối
- **THEN** app báo chưa đăng nhập được và không hiện lại khóa

#### Scenario: Ngắt kết nối
- **GIVEN** đã lưu khóa
- **WHEN** người lớn đăng xuất
- **THEN** khóa bị xóa khỏi kho khóa
