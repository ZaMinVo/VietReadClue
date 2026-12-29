# Kế hoạch MVP ReadClue

**Trạng thái:** ZaMin duyệt cổng 1 ngày 29/12/2026, hoãn Gemma ([ADR-0008](../decisions/ADR-0008-cong-1.md)). Chỗ nào dưới đây nói khác thì theo ADR-0008.

ReadClue là app Mac giúp học sinh lớp 6–9 luyện đọc hiểu tiếng Việt. Người lớn đưa văn bản vào, AI tạo câu hỏi, người lớn duyệt rồi gửi file. Học sinh làm bài không cần tài khoản, thấy đoạn làm căn cứ và ôn lại câu sai.

**Đề nghị lúc này:** cho phép chạy các bước thử ở mục 3. Chưa đề nghị duyệt viết app, vì kiến trúc phụ thuộc kết quả thử.

## 1. ZaMin cần chốt

| # | Câu hỏi | Đề xuất | Cần trước |
|---|---|---|---|
| Q1 | Cho cài Rust, tải Gemma (khoảng 3,5 GB), dùng tài khoản AI của người lớn để thử? | Cho phép, chỉ trong thư mục thử | Bước thử |
| Q2 | Ai là giáo viên chấm? Có Mac M1 8 GB để mượn không? | ZaMin tìm cả hai | Bước thử |
| Q3 | Gửi nội dung 49 yêu cầu P0 | Chưa có thì làm luồng lõi ở mục 2 | Cổng 1 |
| Q4 | Giáo viên, Bảng điểm, Phụ huynh có cần nhiều máy xem chung dữ liệu? | Không trong MVP; chỉ trao đổi bằng file | Cổng 1 |
| Q5 | Rust + egui? ([ADR-0001](../decisions/ADR-0001-ngon-ngu.md)) | Có, nếu thử bộ gõ đạt | Cổng 1 |
| Q6 | Engine nào? ([ADR-0003](../decisions/ADR-0003-engine-mvp.md)) | Claude Code, Codex, API key Anthropic. Gói ChatGPT để sau | Cổng 1 |
| Q7 | Ai hỏi Anthropic và OpenAI về điều khoản? | Người đại diện VietSoft | Cổng 1 |
| Q8 | Ai được đăng nhập AI? ([ADR-0004](../decisions/ADR-0004-ai-duoc-dang-nhap.md)) | Chỉ người lớn, tự xác nhận từ 18 tuổi | Cổng 1 |
| Q9 | Phát hành ở đâu, ai giữ chứng chỉ Apple? ([ADR-0005](../decisions/ADR-0005-kenh-phat-hanh.md)) | V-Eco, kèm DMG cho lớp thử | Cổng 1 |
| Q10 | 10 bài kèm sẵn, mỗi bài 9 câu? ([ADR-0006](../decisions/ADR-0006-bai-co-san.md)) | Có, nhóm tự viết | Cổng 1 |
| Q11 | Danh sách thư viện mới | Duyệt theo mục 6 | Cổng 1 |

Cách chạy Gemma ([ADR-0002](../decisions/ADR-0002-bo-chay-gemma.md)) và cách chấm ([ADR-0007](../decisions/ADR-0007-nguoi-cham.md)) cũng có đề xuất riêng.

## 2. Phạm vi

**Đề xuất P0, luồng lõi:**

1. Người lớn dán chữ, mở PDF hoặc ảnh, sửa lại, rồi lưu.
2. Người lớn kết nối AI, đồng ý gửi, tạo tối đa 5 câu mỗi lượt; app lọc câu lỗi.
3. Người lớn duyệt từng câu rồi xuất file `.readclue`.
4. Học sinh làm bài kèm sẵn hoặc file nhận được, xem căn cứ và giải thích.
5. App đổi mức câu hỏi, hẹn ôn câu sai sau 1, 3, 7 ngày, hiện thống kê.
6. Gemma trên máy, chỉ khi đạt bài đo.

**Đối chiếu 13 nhóm yêu cầu.** Chỉ dựa theo tên nhóm vì chưa có nội dung. "Phủ" nghĩa là luồng lõi có phần tương ứng, không phải đã đáp ứng từng yêu cầu.

| Nhóm | P0 | Mức phủ | Ghi chú |
|---|---|---|---|
| 3.2 Học sinh bắt đầu | 4 | Một phần | Mở app là làm được; chưa rõ có cần hồ sơ học sinh |
| 3.3 Kho bài đọc | 4 | Một phần | 10 bài và bài nhập vào |
| 3.4 Luyện đọc hiểu | 4 | Phủ | |
| 3.5 Chấm bài | 4 | Một phần | Chỉ trắc nghiệm |
| 3.6 Sửa bài | 3 | Một phần | Giải thích và căn cứ |
| 3.7 Ôn tập và tiến độ | 3 | Phủ | |
| 3.8 Đề thi thử | 5 | Chưa phủ | |
| 3.9 Giáo viên | 4 | Một phần | Tạo, duyệt, xuất. Không có lớp học. **Xung đột** |
| 3.10 Bảng điểm | 3 | Chưa phủ | **Xung đột** |
| 3.11 Phụ huynh | 1 | Chưa phủ | **Xung đột** nếu xem từ máy khác |
| 3.12 Nội dung và đo chấm | 5 | Một phần | Có giáo viên duyệt và đo câu hỏi |
| 3.13 Thử nghiệm lớp thật | 4 | Một phần | 5 học sinh, 2 giáo viên |
| 3.14 Nền tảng | 5 | Chưa rõ | Chỉ có tên nhóm |

Tổng 49. Ba nhóm ghi **xung đột** có thể cần tài khoản hoặc đồng bộ, trái với "offline, không đăng nhập". Nếu Spec bắt buộc xem chung, đây là một sản phẩm khác về dữ liệu và pháp lý, và kế hoạch này phải viết lại, không chỉ thêm việc.

**Không làm:** tự luận, đề thi thử, lớp học, tài khoản, đồng bộ, Windows, điện thoại, chat gia sư, PDF quét nhiều trang.

**Giả định:** mỗi máy một học sinh; người lớn có tài khoản AI trả phí hoặc API key; macOS 15 trở lên (bản tối thiểu chưa chốt).

## 3. Thử trước khi chốt kiến trúc

**Chưa có kết quả nào.** Máy hiện tại là Mac M4 16 GB, macOS 15.6.1, chưa có Rust. Nó đo được chất lượng, nhưng không thay được M1 8 GB cho tốc độ và bộ nhớ.

| Bước | Thử gì | Đạt khi (đề xuất) | Không đạt thì |
|---|---|---|---|
| B1 Gemma, Lin | 30 bài, 5 câu mỗi bài, giáo viên chấm | Từ 95% câu sau lọc dùng được; từ 60% câu qua được lọc; 5 câu dưới 60 giây **gồm cả lọc** trên M1 8 GB; không sập | Thử llama.cpp. Vẫn không đạt thì bản đầu không có Gemma, báo ZaMin |
| B2 Harness, Lin | Cùng 30 bài; 20 lần gọi mỗi engine; bài bẫy; hủy giữa chừng | Cùng ngưỡng chất lượng; từ 19/20 lần đúng khuôn; file bẫy không bị đọc lần nào; hủy xong trong 2 giây | Tắt engine đó. Tắt hết thì chỉ còn bài kèm sẵn: dừng dự án để bàn lại |
| B3 egui, Pixel | Telex, VNI, bôi nhiều dòng, 1.500 từ, bàn phím, VoiceOver | Không mất hay lặp chữ; bôi đúng; đọc được câu hỏi | Chuyển giao diện sang SwiftUI, giữ lõi Rust |
| B4 OCR, Lin | 20 ảnh sách, 10 PDF | Từ 98% ký tự đúng | Ghi "thử nghiệm" hoặc bỏ ảnh khỏi MVP; dán chữ vẫn dùng được |
| B5 Đóng gói, Kestrel | App rỗng đã ký, cài qua VietLauncher | Mở được trên máy Mac thứ hai | Dùng DMG đã công chứng |

Đã kiểm tra được trên máy này, chỉ đọc:

- Apple Vision ở chế độ chính xác có liệt kê `vi-VT`; chế độ nhanh thì không. Độ chính xác chưa đo.
- `claude` 2.1.358 và `codex` 0.180.0 có cờ cho đầu ra theo khuôn JSON và bỏ cấu hình người dùng. Chưa chạy thử, chưa biết cách ly tới đâu.
- Proposal ghi Gemma nặng 3,65 GB; file bản thường hiện là 3,49 tỉ byte. App sẽ hiện cỡ thật của bản được ghim.

**Về ngưỡng 95%:** nếu 143/150 câu đạt, khoảng tin cậy 95% là 91–98%. Một lần đo như vậy chưa chứng minh chất lượng thật từ 95%. Báo cáo phải ghi cả khoảng này, và người lớn vẫn phải duyệt mọi bộ xuất ra.

Bài thử dùng văn bản tự viết hoặc hết bản quyền, vì chúng sẽ được gửi tới hãng AI.

## 4. Cách app được chia

```
Giao diện (Pixel) ──lệnh──▶ Hợp đồng rc-contract ──▶ Lõi và AI (Lin) ──▶ CLI / API / Gemma
        ◀──tiến trình, kết quả, lỗi──
```

Giao diện gửi lệnh và nhận ngay một `JobId`. Nó đọc sự kiện sau đó và không bao giờ phải chờ AI.

- **Kết thúc:** mỗi việc có đúng một kết quả cuối: `Done`, `Failed` hoặc `Cancelled`.
- **Tiến trình:** theo giai đoạn (đọc, nhận dạng, tạo vòng 1–2, kiểm 3/5 câu, lưu). Chỉ việc tải mô hình có số byte.
- **Hủy:** xong trong 2 giây, không để lại dữ liệu dở hay tiến trình chạy ngầm.
- **Lỗi:** một danh sách cố định, ví dụ `NotSignedIn`, `ConsentRequired`, `Offline`, `RateLimited`, `TimedOut`, `NoUsableQuestions`, `PdfHasNoText`. Mỗi lỗi có câu tiếng Việt và cho biết thử lại được không.
- **Căn cứ:** vị trí byte trong văn bản đã chuẩn hóa NFC, kèm trích dẫn để đối chiếu.
- **Đáp án:** giao diện chỉ nhận sau khi học sinh trả lời.

**Dữ liệu:** SQLite trên máy với các bảng bài đọc, bộ câu hỏi, câu hỏi, lượt làm, câu trả lời, lịch ôn, báo sai và đồng ý. Khóa API nằm trong Keychain. File `.readclue` là JSON có phiên bản, gồm bài đọc, câu hỏi, đáp án và nguồn.

Toàn bộ kiểu Rust, lệnh SQL và khuôn file: [design.md](../../openspec/changes/add-readclue-mvp/design.md). Lin và Pixel chỉ bắt đầu sau khi hợp đồng này được gộp. Pixel làm với bản giả `rc-fake`, nên không phải chờ AI. Hai người không sửa chung file.

**An toàn AI:** nguy cơ lớn nhất là bài đọc chứa lệnh khiến Codex đọc file trên máy; sandbox chỉ đọc không chặn được việc này. Chi tiết và cách kiểm: [threat model](readclue-threat-model.md).

## 5. Các bước

Viết test trước mã. Test dùng đầu ra giả, không cần mô hình, mạng hay đăng nhập. Danh sách đủ, có file, lệnh và tiêu chí từng bước: [tasks.md](../../openspec/changes/add-readclue-mvp/tasks.md).

| Nhóm | Phụ trách | File chính | Cách kiểm | Xong khi |
|---|---|---|---|---|
| 1. Thử B1–B5 | Lin, Pixel, Kestrel | `spikes/`, `docs/spikes/` | Bảng mục 3 | Có số đo; Ada cập nhật ADR |
| **Cổng 1** | ZaMin | Kế hoạch, spec, ADR, thư viện | Đọc và chốt Q3–Q11 | Ghi "duyệt" |
| 2. Khung và hợp đồng | Kestrel, Lin, Rigel | `Cargo.toml`, `rc-contract`, `rc-fake` | `cargo test -p rc-accept contract_fake` | Pixel đồng ý hợp đồng |
| 3. Lõi, dữ liệu, nhập | Lin | `rc-core`, `rc-service`, `rc-import` | `cargo test -p rc-core` và các crate kia | Qua kịch bản spec |
| 4. AI | Lin | `rc-ai` | `cargo test -p rc-ai` | Qua với CLI giả, hủy sạch |
| 5. Giao diện | Pixel | `rc-app` | `cargo test -p rc-app` | Đủ luồng với bản giả |
| 6. Ghép, 10 bài, nghiệm thu | Kestrel, Ada, Rigel | `rc-main`, `content/`, `rc-accept` | `cargo test --workspace` | Mỗi kịch bản có bằng chứng |
| 7. Đo lại, ký, dùng thử | Lin, Kestrel, ZaMin, Rigel | `packaging/`, `docs/qa/` | `codesign`, `spctl`, `cargo deny check` | Báo cáo release đủ |
| **Cổng 2** | ZaMin | `docs/qa/release.md` | Đọc rủi ro còn lại | Ghi "duyệt release", rồi mới merge |

Nhóm 3 và 4 chạy song song với nhóm 5. ZaMin tìm giáo viên ngay từ nhóm 1. Mọi mã nằm trên nhánh, không vào `main` trước cổng 2.

**Thời gian:** chưa đưa lịch vì chưa có Spec và số đo. Phần chờ người khó rút ngắn: chấm tối đa 690 câu, khoảng 23 giờ công nếu 2 phút mỗi câu (phỏng đoán), V-Eco duyệt trong 3 ngày làm việc, và lớp dùng thử cần ít nhất 11 ngày để đi hết chu kỳ ôn 1, 3, 7 ngày.

## 6. Thư viện cần duyệt

- **Giao diện:** eframe, egui, rfd; egui_kittest cho test. Phông Be Vietnam Pro.
- **Dữ liệu:** serde, serde_json, rusqlite, uuid, time, sha2, tempfile, thiserror.
- **Chữ và nhập:** unicode-normalization, regex, objc2-vision, objc2-pdf-kit.
- **AI và khóa:** ureq, keyring, secrecy, rustix.
- **Công cụ:** Rust, cargo-deny, cargo-audit, OpenSpec CLI.
- **Chờ B1:** LiteRT-LM hoặc llama-cpp-2.

Thư viện Rust trực tiếp dùng MIT, Apache-2.0, Zlib hoặc Unicode-3.0; phụ thuộc gián tiếp và phông của egui kéo thêm giấy phép khác (xem ADR-0008). Phiên bản nằm trong `design.md`.

## 7. Rủi ro và cách quay lui

| Rủi ro | Dấu hiệu | Làm gì |
|---|---|---|
| Câu hỏi sai | Dưới 95% khi đo, hoặc nhiều báo sai | Tắt engine đó; thu hồi bài kèm sẵn bị lỗi |
| Codex hoặc Claude đọc file ngoài | File bẫy lộ một lần | Tắt engine, chỉ còn API key |
| Điều khoản không cho dùng gói cá nhân | Anthropic hoặc OpenAI trả lời không | Chỉ giữ API key |
| Hãng đổi mô hình | Chất lượng giảm giữa hai bản | Đo lại mỗi bản; ghi tên mô hình vào từng bộ |
| Không có giáo viên hoặc M1 8 GB | Q2 chưa trả lời | Không qua cổng 1; không phát hành Gemma |
| Ít học sinh có Mac | Không tìm đủ 5 em | Dừng trước nhóm 7, bàn lại nền tảng |
| Dữ liệu trẻ em | Chưa có ý kiến pháp lý | Không thử với học sinh |

**Quay lui bản phát hành:** giữ bộ cài trước cùng mã kiểm; mỗi engine tắt được bằng một bản đóng gói mới; sao lưu SQLite trước khi đổi cấu trúc. App không có công tắc từ xa vì không gọi mạng ngầm, nên bản lỗi chỉ sửa được khi người dùng cập nhật.

## 8. Định nghĩa hoàn thành

- Mỗi kịch bản trong spec có test đạt hoặc bước kiểm tay có ghi lại.
- `cargo fmt`, `clippy`, `test`, `deny`, `audit` đều đạt trên CI.
- Mọi engine có trong bản phát hành đạt B1 hoặc B2 bằng mã thật.
- Mọi câu kèm sẵn có giáo viên duyệt; không có văn bản vi phạm bản quyền.
- Luồng học sinh không mở kết nối mạng nào; không tìm thấy khóa trong log hay file xuất.
- App đã ký, công chứng, cài và gỡ được trên máy Mac thứ hai.
- Ít nhất 4 trong 5 học sinh làm xong một bài không cần giúp.
- ZaMin duyệt release trước khi merge.

## 9. Điểm yếu và mâu thuẫn trong proposal

1. **Học sinh khó dùng văn bản tự chọn.** Không có người lớn hoặc Gemma thì các em nhập được bài nhưng không tạo được câu hỏi. Điểm khác biệt chính vì vậy phụ thuộc vào người lớn, hoặc vào mô hình chưa đo.
2. **Gói ChatGPT chưa chắc dùng được.** OpenAI nói đợt đầu chỉ dành cho đối tác được chọn.
3. **Claude Code nằm sát ranh giới điều khoản.** Người dùng được tự đăng nhập, nhưng app thứ ba không được chuyển yêu cầu qua gói cá nhân thay họ.
4. **60 giây có thể không đủ.** Hai lớp kiểm bằng mô hình làm số lời gọi tăng từ 1 lên 3, tối đa 6 khi phải tạo thêm.
5. **"Có nguyên văn" không có nghĩa là căn cứ đúng.** Chỉ người chấm xác nhận được. Luật "chỉ đọc căn cứ" còn dễ loại oan câu hỏi ý chính.
6. **98% ký tự đúng vẫn là nhiều lỗi:** khoảng 90 ký tự sai trong một bài 4.500 ký tự. Người dùng bắt buộc phải sửa.
7. **5 câu mỗi bài không đủ để đổi mức.** Vì vậy đề xuất 9 câu cho bài kèm sẵn.
8. **"Người lớn duyệt" chỉ là lời tự khai.** App không có tài khoản nên không xác minh được; file cũng chứa đáp án đọc được.
9. **Che số không che được tên người hay chuyện riêng** trong bài.
10. **"Không cần đăng nhập" không đúng lúc cài:** V-Eco yêu cầu tài khoản VietSoft.

## Kết quả bước thử

**B2 (29/12/2026, chi tiết ở `docs/spikes/harness.md`):** Claude Code và Codex đạt phần kỹ thuật: 20/20 đúng khuôn, canary không bị đọc, hủy chậm nhất 1,11 giây. Codex chỉ đạt khi tắt thêm công cụ. Chưa engine nào đạt trọn B2: chưa chấm chất lượng 30 bài (chưa có giáo viên), điều khoản gói cá nhân còn mở. API key chưa thử.
