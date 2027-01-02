# Báo cáo rủi ro release: BẢN NHÁP, chưa trình duyệt

Ngày 02/01/2027. Bảng kiểm tra đo trên `main` tại `59f3a33`, Mac của đội. Mục quay lui và quyền riêng tư cập nhật sau khi
`main` có `6283d9f` (PR #24); không chạy lại bảng kiểm tra ở commit đó.

## Kết luận: **Not ready**

Mã qua các kiểm tra tự động chạy tại máy, nhưng chưa có giáo viên duyệt nội dung, chưa ký và công chứng app, chưa
thử với học sinh, chưa có duyệt release. Bốn việc này cần người, không thay được bằng test. Bản `.app` chưa ký chỉ
dùng để thử trên máy tự dựng, không phát cho người khác.

## Kiểm tra đã chạy tại `59f3a33`

| Kiểm tra | Kết quả |
|---|---|
| `openspec validate --all --strict` | 3 đạt, 0 lỗi |
| `cargo fmt --all --check` | đạt |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | đạt |
| `cargo test --locked --workspace` | 303 đạt, 0 lỗi, 7 bỏ qua (chưa chạy) |
| `cargo deny check` | đạt |
| `cargo audit` | đạt, 4 cảnh báo đã cho phép |
| `clippy` và `test -p rc-service` với `disable-claude-code`, `disable-codex`, `disable-api-key` | mỗi chế độ đạt, 61 test |

CI trên `main` của `59f3a33` bị hủy do có commit mới; của `6283d9f` còn đang xếp hàng lúc cập nhật. Lần CI xanh gần nhất
thấy trên `main` là `ae92bc5`. Chưa dựng thử gói và chưa bấm thử app trong lần đo này.

## Định nghĩa hoàn thành

| # | Điều kiện (tóm tắt) | Tình trạng | Bằng chứng | Còn thiếu |
|---|---|---|---|---|
| 1 | Mọi kịch bản spec có test đạt hoặc bước kiểm tay có ghi | **Còn thiếu** | Test ở trên; [trace.md](trace.md) nối theo **yêu cầu**, không theo từng kịch bản | Bảng theo kịch bản; ghi nhận kiểm tay (chưa có lượt nào); Telex, VNI, VoiceOver |
| 2 | `fmt`, `clippy`, `test`, `deny`, `audit` đạt trên CI | **Còn thiếu** | Đạt tại máy | CI xanh ở đúng commit phát hành |
| 3 | Mọi engine phát hành đạt B1 hoặc B2 bằng mã thật | **Còn thiếu** | [Bước thử B2](../spikes/harness.md): Claude Code đạt phần kỹ thuật, Codex đạt có điều kiện, bằng mã thử; [chạy Codex qua mã app](../spikes/codex-e2e.md) ở bản cũ | Giáo viên chấm chất lượng; API key chưa thử; đo lại bằng mã và phiên bản CLI của bản phát hành; chốt engine nào được bật |
| 4 | Câu kèm sẵn có giáo viên duyệt; không vi phạm bản quyền | **Còn thiếu** | [content/README.md](../../content/README.md): văn bản do AI soạn, chủ dự án đã đồng ý | Giáo viên duyệt 10 bộ; kiểm dữ kiện các bộ 1, 4, 5, 6; chưa rà trùng lặp văn bản |
| 5 | Luồng học sinh không mở mạng; khóa không có trong log, file xuất | **Đạt một phần** | Trên `main`: test `privacy` chạy trong sandbox chặn mạng; test trong `rc-ai/src/api.rs`: lỗi không chứa khóa; app chỉ in lỗi khởi động, dữ liệu xuất lấy từ cơ sở dữ liệu còn khóa nằm trong Keychain (đọc mã). Merge sau lần đo: xem mục "Quyền riêng tư: merge sau lần đo" | Đo mạng app thật **lúc làm bài**; kết nối trễ hơn 10 giây; các điểm ở [privacy.md](privacy.md); test quét file xuất tìm khóa |
| 6 | App ký, công chứng, cài và gỡ trên Mac thứ hai | **Còn thiếu** | Script đóng gói [chưa ký](../../packaging/README.md) | Tài khoản Apple Developer, ký, công chứng, thử trên máy thứ hai |
| 7 | Ít nhất 4/5 học sinh tự làm xong một bài | **Còn thiếu** | Không có | Đồng ý của phụ huynh, buổi dùng thử |
| 8 | Chủ dự án duyệt release trước khi merge | **Còn thiếu** | Không có | Duyệt sau khi đọc báo cáo bản cuối. Mã đã vào `main` trước bước này; `main` chưa phải bản phát hành |

### Quyền riêng tư: merge sau lần đo

Hai PR dưới đây đã merge vào `main` (`191a064`) sau lần đo ở trên, ngày 02/01/2027. Bảng kiểm tra không được chạy lại ở commit đó.

- [PR #26](https://github.com/ZaMinVo/VietReadClue/pull/26) (`6ae437c`): app thật dựng từ `59f3a33`, mở và để yên hơn 5 phút,
  không thấy kết nối bằng `nettop`/`lsof` (hai công cụ này bỏ sót kết nối ngắn); một lượt khác trong sandbox cấm mạng
  và `fork` không bị giết. Đã soát câu chữ và các bước, **không đo lại**. Lúc làm bài, ôn, xem thống kê và khu người
  lớn chưa đo.
- [PR #27](https://github.com/ZaMinVo/VietReadClue/pull/27) (`5a6fc52`): test chờ thêm 10 giây để bắt kết nối trễ, nhập chữ, ảnh, PDF
  qua nút trên giao diện (ảnh và PDF chỉ tới bản nháp), chạy tới lượt kiểm và lượt giải bằng engine giả. Cấy lệnh mạng
  tạm thì test đỏ. Chưa gồm kéo thả tệp, PDF quét, báo lỗi câu hỏi, hủy việc, xóa bài, và không chạy CLI thật.

## Rủi ro còn mở

| Rủi ro | Khả năng | Tác động | Xử lý trước khi phát |
|---|---|---|---|
| Câu hỏi hoặc đáp án sai đến học sinh | Cao, vì chưa đo chất lượng | Cao | Giáo viên duyệt bộ kèm sẵn; người lớn duyệt bộ AI |
| Bộ `.readclue` nhập từ ngoài được coi là đã duyệt | Trung bình | Cao | Chỉ nhập tệp từ người tin cậy; nói rõ trong hướng dẫn |
| CLI của hãng đổi hành vi (đọc file, dùng công cụ, gửi thêm dữ liệu) | Trung bình | Cao | Chạy lại canary theo phiên bản phát hành; không đạt thì tắt engine bằng cờ đóng gói |
| Điều khoản gói cá nhân không cho cách dùng này | Chưa biết | Cao | Hỏi hãng; chưa rõ thì tắt engine |
| Dữ liệu trẻ em chưa có ý kiến pháp lý | Chưa biết | Cao | Không thử với học sinh trước khi có đồng ý phù hợp |
| Gõ tiếng Việt hoặc trình đọc màn hình lỗi | Chưa biết | Trung bình đến cao | Kiểm tay Telex, VNI, VoiceOver |
| Che số điện thoại không che tên, địa chỉ | Cao (giới hạn đã biết) | Trung bình | Nhắc người lớn đọc lại đoạn trước khi gửi |
| OCR mới đo trên ảnh giả lập | Trung bình | Trung bình | Thử ảnh sách thật; giữ bước người dùng sửa chữ |

## Thứ tự phát hành đề xuất

| Bước | Ai | Điều kiện sang bước sau |
|---|---|---|
| 1. Chốt commit, CI xanh, kiểm tay đủ luồng | Đội kỹ thuật | Không còn lỗi mức cao |
| 2. Giáo viên duyệt nội dung và chấm câu AI | Chủ dự án mời, đội chuẩn bị | Điều kiện 3, 4 đạt |
| 3. Ký, công chứng, cài và gỡ trên Mac thứ hai | Chủ dự án (tài khoản), DevOps | Điều kiện 6 đạt |
| 4. Dùng thử nhóm nhỏ | Chủ dự án, giáo viên | Điều kiện 7 đạt |
| 5. Duyệt release, rồi mới tag và phát | Chủ dự án | Điều kiện 8 |

## Quay lui

- Chưa có bản nào được phát hành (không có tag hay release trên GitHub), nên hiện không có người dùng để quay lui.
- Mã: revert merge commit qua PR.
- App: giữ bản trước kèm mã kiểm; trước khi nâng cấp, thoát app và sao lưu `~/Library/Application Support/ReadClue/`.
  Quay lui thì cất dữ liệu hiện tại, khôi phục bản sao lưu, rồi thay app; chưa có bản sao lưu thì dừng. Các bước ở
  [packaging/README.md](../../packaging/README.md). Chưa thử giữa hai phiên bản app.
- Dữ liệu: `user_version` hiện là 1; app từ chối cơ sở dữ liệu có mức cao hơn thay vì ghi đè.
- Engine lỗi: dựng lại với cờ tắt engine tương ứng. Bản đã cài không tắt từ xa được, phải phát bản mới.
- Câu hỏi kèm sẵn sai: phát bản mới; chưa kiểm việc thay bộ đã nằm trong máy người dùng.

## Theo dõi sau phát hành

App không gửi số liệu về, nên phải theo dõi bằng người: giáo viên và phụ huynh báo câu sai, lỗi cài đặt, lỗi gõ.
Trước khi phát cần chỉ định người nhận báo lỗi và nhịp rà (đề xuất: hằng ngày trong tuần đầu).

## Lưu ý cần nói với người dùng

- Câu hỏi AI có thể sai; người lớn duyệt trước khi giao cho học sinh.
- Khi người lớn tạo câu hỏi bằng AI, đoạn văn được gửi tới hãng đã chọn. Xem [quyền riêng tư](../rieng-tu.md).
- Sao lưu dữ liệu trước khi nâng cấp; app không tự sao lưu.
- Những gì chưa làm: [giới hạn](../gioi-han.md).

## Để đổi kết luận

- **Ready with conditions** (chỉ cho thử nội bộ, không có học sinh): CI xanh ở commit thử, kiểm tay đủ luồng, và đo mạng app thật lúc làm bài không thấy kết nối.
- **Ready**: đủ cả 8 điều kiện.

[trace.md](trace.md) được đối chiếu ở `aac2ca6`, cũ hơn commit đo ở đây; một số mục "Còn thiếu" trong đó đã được làm
sau và cần cập nhật (PR #29 cập nhật phần quyền riêng tư).
