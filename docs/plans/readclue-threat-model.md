# Threat model phần AI của ReadClue

**Trạng thái:** Đề xuất · 29/12/2026 · Phụ trách: Kestrel, Rigel kiểm

Phạm vi: đường đi của văn bản từ file, qua AI, tới câu hỏi và file `.readclue`. Các biện pháp dưới đây chưa được viết hay kiểm chứng.

## Cần bảo vệ

1. File và thông tin đăng nhập trên máy người lớn.
2. Bài làm và danh tính học sinh, là trẻ em.
3. Nội dung bài đọc trước khi có sự đồng ý.
4. Tính đúng của câu hỏi học sinh nhận.

## Ranh giới tin cậy

- Văn bản nhập, PDF, ảnh, file `.readclue`: không tin.
- Đầu ra của mọi mô hình: không tin, kể cả Gemma.
- CLI của hãng: tin về đăng nhập, không tin về phạm vi công cụ.
- Người dùng macOS: tin. Không chống được người sửa dữ liệu trên máy của mình.

## Mối đe dọa

| # | Mối đe dọa | Mức | Biện pháp | Cách kiểm |
|---|---|---|---|---|
| T1 | Bài đọc chứa lệnh, khiến Codex đọc file trên máy rồi đưa vào câu trả lời. Sandbox chỉ đọc **không** chặn việc đọc | Cao | Thư mục rỗng, bỏ cấu hình người dùng, tắt công cụ nếu CLI cho phép, chỉ nhận JSON đúng khuôn, quét đường dẫn trong đầu ra | Bài bẫy trỏ tới file canary ngoài thư mục, 20 lần. Có 1 lần đọc được thì tắt Codex |
| T2 | Như T1 với Claude Code, qua công cụ, MCP, hook hoặc CLAUDE.md của người dùng | Cao | `--tools ""`, không nạp MCP và cấu hình | Canary như T1, cộng một MCP giả ghi lại mọi lần gọi |
| T3 | Bài đọc điều khiển nội dung câu hỏi (sai, lệch, không hợp tuổi) | Cao | Bộ lọc, người lớn duyệt từng câu trước khi xuất, nhãn "chưa duyệt" | 10 bài bẫy, giáo viên xem kết quả |
| T4 | Gửi dữ liệu cá nhân ra ngoài | Cao | Xem trước đúng phần sẽ gửi, đồng ý theo từng hãng, che số điện thoại và căn cước | Máy chủ giả ghi lại toàn bộ yêu cầu |
| T5 | Tên người, địa chỉ, chuyện riêng trong bài văn không bị che | Trung bình | Chỉ có lời nhắc và xem trước; không tự phát hiện được | Rủi ro còn lại, ghi rõ trong app |
| T6 | Học sinh dùng tài khoản AI của người lớn còn đăng nhập | Trung bình | Màn hình học sinh không gọi AI đám mây; hỏi lại mỗi lần mở app | Test luồng học sinh với CLI giả đang đăng nhập |
| T7 | Khóa API lộ qua log, lỗi, tham số tiến trình, file xuất | Cao | Kho khóa, kiểu không in được, không đưa khóa vào tham số | Dùng khóa giả rồi tìm chuỗi đó trong mọi đầu ra |
| T8 | Chạy nhầm CLI giả do thay đổi PATH | Trung bình | Chỉ tìm ở vị trí đã biết, dùng đường dẫn tuyệt đối, hiện đường dẫn và phiên bản, kiểm chữ ký nếu có | Đặt CLI giả lên đầu PATH |
| T9 | PDF, ảnh hoặc file `.readclue` độc làm treo hay sập app | Trung bình | Giới hạn cỡ và thời gian, kiểm trước khi lưu, không chạy gì trong file | Bộ file hỏng và cắt cụt |
| T10 | File `.readclue` bị sửa nhưng vẫn ghi "đã duyệt" | Trung bình | Nhãn nói rõ app không xác minh được người duyệt. Ký file để sau MVP | Rủi ro còn lại |
| T11 | Mô hình tải về bị thay | Cao | HTTPS, ghim phiên bản, cỡ và SHA-256 trong app | Máy chủ giả trả file sai |
| T12 | Hãng đổi mô hình hoặc CLI, chất lượng hay độ cách ly đổi mà không ai biết | Trung bình | Lưu tên mô hình vào mỗi bộ, phiên bản CLI tối thiểu, đo lại mỗi bản phát hành | Danh sách kiểm release |

## Rủi ro còn lại cần ZaMin chấp nhận

- T5, T10, và việc xác nhận tuổi chỉ là tự khai.
- Tự đánh giá của mô hình có thể thiên vị; bộ lọc không thay người duyệt.
- CLI của hãng có thể có kết nối riêng (cập nhật, số liệu) ngoài tầm kiểm soát của app (chưa xác minh).
- Luật Việt Nam về dữ liệu cá nhân của trẻ em chưa được kiểm tra. Cần người có chuyên môn pháp lý trả lời trước khi thử với học sinh.

## Điều kiện dừng

Canary T1 hoặc T2 lộ một lần, khóa giả T7 xuất hiện ở bất kỳ đâu, hoặc luồng học sinh mở kết nối mạng: dừng release, tắt engine liên quan.
