## Why

Học sinh không có AI chỉ có 10 bài kèm sẵn để luyện. Hiện ai cũng xóa được các bài này mà không cần vào khu người lớn; xóa là mất cả bài làm và bài không tự hồi lại. Ngoài ra, nhập lại một file cũ có thể âm thầm đưa bộ đang chờ duyệt về đã duyệt, bỏ qua quyết định của người lớn.

## What Changes

- Xóa bài kèm sẵn chỉ được trong khu người lớn. Lõi chặn; giao diện chỉ ẩn nút cho dễ hiểu.
- `DocumentSummary` có thêm `source` để giao diện biết bài nào là bài kèm sẵn.
- Nhập file không bao giờ đổi trạng thái duyệt của câu đã có trên máy. Ở ngoài khu người lớn, file trỏ tới bộ còn là bản nháp thì bị từ chối bằng `AdultRequired`.

Hai việc gộp một change vì cùng một luật (học sinh không đổi được nội dung do người lớn quản), cùng sửa `rc-service` và cùng kiểm bằng trạng thái khu người lớn.

Không làm:

- Không chặn học sinh xóa bài tự nhập hoặc bài từ file `.readclue`.
- Không thêm chức năng khôi phục bài kèm sẵn; bài đã xóa trước bản này không hồi lại.
- Không thêm mật khẩu: khu người lớn vẫn là tự xác nhận từ 18 tuổi.
- Không thêm chữ ký cho file `.readclue`, không chặn nhập file có nội dung khác bộ đang chờ duyệt.

## Capabilities

### New Capabilities

- `adult-content-control`: quyền xóa bài kèm sẵn và giữ trạng thái duyệt khi nhập file.

### Modified Capabilities

Không có. `openspec/specs/` còn trống, nên change này chỉ thêm yêu cầu mới, không sửa yêu cầu của `add-readclue-mvp`.

## Impact

- Mã: `rc-contract`, `rc-service`, `rc-fake`, `rc-app`, `rc-accept`.
- Dữ liệu học sinh: bài làm của bài kèm sẵn không còn bị mất do học sinh xóa bài. Không đổi cấu trúc cơ sở dữ liệu, không có migration.
- Chấm điểm: không.
- File `.readclue`: định dạng không đổi; đổi cách xử lý khi nhập lại.
- Dữ liệu gửi ra ngoài: không.
