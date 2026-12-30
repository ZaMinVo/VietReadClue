## Purpose

Giữ nội dung do người lớn quản, gồm bài kèm sẵn và trạng thái duyệt, không bị đổi từ màn hình học sinh hay do nhập file.

## ADDED Requirements

### Requirement: Chỉ khu người lớn xóa được bài kèm sẵn
Lõi SHALL từ chối xóa bài kèm sẵn khi không ở trong khu người lớn, trả `AdultRequired` và SHALL NOT đổi dữ liệu nào. Luật này SHALL tính theo nguồn của bài đọc, không theo nhãn của bộ câu hỏi.

#### Scenario: Người lớn xóa bài kèm sẵn
- **GIVEN** đang ở trong khu người lớn và có 10 bài kèm sẵn
- **WHEN** gửi `DeleteDocument` cho một bài kèm sẵn
- **THEN** lệnh trả `Unit`, còn 9 bài
- **AND** mở lại app thì bài đó không hồi lại

#### Scenario: Học sinh xóa bài kèm sẵn
- **GIVEN** ở ngoài khu người lớn, bài kèm sẵn đã có 1 câu trả lời
- **WHEN** gửi `DeleteDocument` cho bài đó
- **THEN** lệnh trả lỗi `AdultRequired`, không thử lại được
- **AND** vẫn còn đủ 10 bài và 1 câu trả lời

#### Scenario: Vừa rời khu người lớn
- **GIVEN** người lớn đã vào rồi rời khu người lớn
- **WHEN** gửi `DeleteDocument` cho một bài kèm sẵn
- **THEN** lệnh trả lỗi `AdultRequired` và bài vẫn còn

#### Scenario: Mở lại app
- **GIVEN** người lớn đang ở trong khu người lớn thì app đóng
- **WHEN** app mở lại và gửi `DeleteDocument` cho một bài kèm sẵn
- **THEN** lệnh trả lỗi `AdultRequired` và bài vẫn còn

#### Scenario: Bài kèm sẵn đã được người lớn sửa câu hỏi
- **GIVEN** người lớn đã sửa và duyệt lại một câu của bài kèm sẵn, nên bộ mang nhãn `AdultApproved`, rồi rời khu người lớn
- **WHEN** gửi `DeleteDocument` cho bài đó
- **THEN** lệnh trả lỗi `AdultRequired` và bài vẫn còn

### Requirement: Bài không kèm sẵn vẫn xóa được như cũ
Lõi SHALL cho xóa bài có nguồn khác bài kèm sẵn ở cả hai khu.

#### Scenario: Học sinh xóa bài tự nhập
- **GIVEN** ở ngoài khu người lớn và có một bài dán từ chữ
- **WHEN** gửi `DeleteDocument` cho bài đó
- **THEN** lệnh trả `Unit` và bài không còn trong danh sách

#### Scenario: Bài kèm sẵn nhập lại từ file
- **GIVEN** người lớn đã xóa một bài kèm sẵn, nhập lại bài đó từ file `.readclue`, rồi rời khu người lớn
- **WHEN** gửi `DeleteDocument` cho bài vừa nhập
- **THEN** lệnh trả `Unit` vì bài này có nguồn là file

#### Scenario: Bài không tồn tại
- **GIVEN** một mã bài không có trên máy
- **WHEN** gửi `DeleteDocument` với mã đó, ở trong hoặc ngoài khu người lớn
- **THEN** lệnh trả lỗi `NotFound`

### Requirement: Giao diện phân biệt bài kèm sẵn
Danh sách bài đọc SHALL cho biết nguồn từng bài. Giao diện SHALL chỉ hiện nút xóa bài kèm sẵn khi đang ở trong khu người lớn, và SHALL nói rõ hậu quả trước khi xóa.

#### Scenario: Màn hình học sinh
- **GIVEN** ở ngoài khu người lớn, có một bài kèm sẵn và một bài tự nhập
- **WHEN** mở danh sách bài đọc đã lưu
- **THEN** chỉ bài tự nhập có nút "Xóa"

#### Scenario: Người lớn xác nhận xóa
- **GIVEN** đang ở trong khu người lớn
- **WHEN** bấm "Xóa" ở một bài kèm sẵn
- **THEN** giao diện báo bài không tự hồi lại và bài làm cũng bị xóa
- **AND** chưa gửi lệnh xóa cho tới khi bấm "Xác nhận xóa"

#### Scenario: Rời khu người lớn khi đang hỏi xác nhận
- **GIVEN** đang hỏi xác nhận xóa một bài kèm sẵn
- **WHEN** rời khu người lớn
- **THEN** bước xác nhận đóng lại và bài đó không còn nút "Xóa"

#### Scenario: Lõi từ chối xóa
- **GIVEN** đang hỏi xác nhận xóa
- **WHEN** lệnh xóa trả lỗi `AdultRequired`
- **THEN** giao diện hiện lỗi, đóng bước xác nhận và bài vẫn trong danh sách

### Requirement: Nhập file không đổi trạng thái duyệt
Khi file khớp một bộ đã có, việc nhập SHALL NOT đổi trạng thái duyệt của câu nào hay nhãn của bộ. Nếu bộ đó là bản nháp và đang ở ngoài khu người lớn, lõi SHALL trả lỗi `AdultRequired`.

#### Scenario: Học sinh nhập lại file của bộ đã duyệt
- **GIVEN** bộ đã duyệt đủ và có lịch sử làm bài
- **WHEN** nhập lại đúng file đó ngoài khu người lớn
- **THEN** lệnh trả tóm tắt của bộ cũ, không có bộ thứ hai và lịch sử giữ nguyên

#### Scenario: Học sinh nhập file cũ của bộ đang chờ duyệt lại
- **GIVEN** người lớn duyệt đủ 5 câu, xuất file, đưa 1 câu về chờ duyệt mà không đổi nội dung, rồi rời khu người lớn
- **WHEN** nhập file đã xuất
- **THEN** lệnh trả lỗi `AdultRequired`
- **AND** học sinh không thấy bộ này, và người lớn vẫn thấy 4 trên 5 câu đã duyệt

#### Scenario: Người lớn nhập file cũ của bộ đang chờ duyệt lại
- **GIVEN** cùng bộ trên nhưng đang ở trong khu người lớn
- **WHEN** nhập file đã xuất
- **THEN** lệnh trả tóm tắt có nhãn `AiDraft` với 4 trên 5 câu đã duyệt
- **AND** giao diện báo bộ đang chờ duyệt, không báo "Đã nhập"

#### Scenario: Mọi câu đã bị bỏ
- **GIVEN** người lớn đã bỏ mọi câu của bộ sau khi xuất, rồi rời khu người lớn
- **WHEN** nhập file đã xuất
- **THEN** lệnh trả lỗi `AdultRequired` và mọi câu vẫn bị bỏ

#### Scenario: Bộ chưa có trên máy
- **GIVEN** máy chưa có bộ nào cùng nội dung với file hợp lệ
- **WHEN** nhập file ngoài khu người lớn
- **THEN** bộ được thêm với nhãn `AdultApproved` và làm được ngay

#### Scenario: File hỏng
- **GIVEN** máy có một bộ đang chờ duyệt lại
- **WHEN** nhập một file bị hỏng
- **THEN** lệnh trả lỗi `SetInvalid` và bộ đó không đổi
