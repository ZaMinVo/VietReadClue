Mỗi task: viết test trước, thấy đỏ đúng lý do, rồi mới viết mã. Không task nào cần mô hình thật, trừ nhóm 1 và 7. "Kiểm chung" là `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Đường dẫn `rc-*` nằm trong `crates/`.

## 1. Bước thử (cần ZaMin cho phép riêng, mã bỏ đi trong `spikes/`, không gộp vào sản phẩm)

- [ ] 1.1 (HOÃN, ADR-0008) Lin: chạy Gemma 4 E4B trên 30 bài. File: `spikes/gemma/`, `docs/spikes/gemma.md`. Kiểm: script in JSON kết quả từng câu, thời gian, bộ nhớ đỉnh. Đạt: các ngưỡng B1 của kế hoạch
  - Chưa tick: hoãn theo ADR-0008.
- [ ] 1.2 Lin: nối Claude Code, Codex, API key. File: `spikes/harness/`, `docs/spikes/harness.md`. Kiểm: chạy 20 lần mỗi engine, bài bẫy trỏ tới file canary, hủy giữa chừng. Đạt: ngưỡng B2
  - Chưa tick: API key chưa thử và chưa chấm chất lượng 30 bài.
- [ ] 1.3 Pixel: thử egui với Telex/VNI, bôi nhiều dòng, 1.500 từ, VoiceOver. File: `spikes/egui/`, `docs/spikes/egui.md`. Kiểm: danh sách thao tác tay có ảnh chụp. Đạt: ngưỡng B3
  - Chưa tick: Telex, VNI, VoiceOver chưa thử tay.
- [ ] 1.4 Lin: OCR 20 ảnh, lấy chữ 10 PDF. File: `spikes/ocr/`, `docs/spikes/ocr.md`. Kiểm: script tính tỉ lệ ký tự đúng. Đạt: ngưỡng B4
  - Chưa tick: mới đo trên ảnh giả lập, chưa có ảnh chụp sách thật.
- [ ] 1.5 Kestrel: ký, công chứng và gói một app rỗng cho V-Eco. File: `spikes/packaging/`, `docs/spikes/packaging.md`. Kiểm: `spctl -a -vv <app>` trên máy thứ hai. Đạt: ngưỡng B5
  - Chưa tick: chưa làm, cần chứng chỉ Apple và máy thứ hai.
- [ ] 1.6 Ada: ghi kết quả vào kế hoạch, ADR-0001 và ADR-0002, trình cổng 1. File: `docs/plans/`, `docs/decisions/`. Kiểm: đọc lại, mỗi ngưỡng B1–B5 có số đo. Đạt: ZaMin ghi "duyệt"
  - Chưa tick: kế hoạch chưa ghi số đo đủ B1–B5.

## 2. Nền và hợp đồng (sau cổng 1)

- [x] 2.1 Kestrel: khung workspace, CI, `deny.toml`. File: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `.github/`, `rc-main`. Kiểm: kiểm chung, `cargo deny check`, `cargo audit`. Đạt: CI xanh trên repo rỗng
- [ ] 2.2 Lin: `rc-contract` đúng `design.md` mục 2. File: `rc-contract/`. Kiểm: `cargo test -p rc-contract`. Đạt: Pixel ký vào PR
  - Chưa tick: chưa thấy chữ ký của người làm giao diện trên PR.
- [x] 2.3 Lin: `rc-fake` có kịch bản thành công, chậm, lỗi từng loại, hủy. File: `rc-fake/`. Kiểm: `cargo test -p rc-fake`. Đạt: mỗi `ErrorKind` gọi ra được; sau đó giao cho Pixel
- [x] 2.4 Rigel: bộ test hợp đồng chạy được trên mọi cài đặt của trait. File: `rc-accept/src/contract.rs`. Kiểm: `cargo test -p rc-accept contract_fake`. Đạt: `rc-fake` qua; bản cố tình gửi hai sự kiện kết thúc bị bắt

## 3. Lõi và dữ liệu (Lin, song song với nhóm 5)

- [x] 3.1 Lin: bộ lọc chắc chắn và tìm vị trí căn cứ. File: `rc-core/src/filter/`. Kiểm: `cargo test -p rc-core filter`. Đạt: qua test cho từng `DropReason`, có dữ liệu NFD
- [x] 3.2 Lin: đổi mức, lịch ôn, thống kê. File: `rc-core/src/{level,schedule,stats}.rs`. Kiểm: `cargo test -p rc-core`. Đạt: qua mọi kịch bản reading-practice, mistake-review, learning-analytics thuộc phần tính
- [x] 3.3 Lin: đọc ghi `.readclue`. File: `rc-core/src/setfile.rs`. Kiểm: `cargo test -p rc-core setfile`. Đạt: ghi rồi đọc không đổi; file sửa tay bị từ chối, không panic
- [x] 3.4 Lin: SQLite và hàng đợi việc. File: `rc-service/`. Kiểm: `cargo test -p rc-service` và `cargo test -p rc-accept contract_real`. Đạt: bộ test hợp đồng qua với `ScriptedEngine`; buộc đóng không mất câu trả lời
- [x] 3.5 Lin: nhập chữ, PDF, ảnh. File: `rc-import/`. Kiểm: `cargo test -p rc-import`. Đạt: qua mọi kịch bản document-import

## 4. AI (Lin, sau 3.1)

- [x] 4.1 Lin: quy trình tạo và lọc với engine giả. File: `rc-ai/src/pipeline/`. Kiểm: `cargo test -p rc-ai pipeline`. Đạt: tối đa 6 lời gọi; đủ kịch bản quiz-generation
- [x] 4.2 Lin: engine Claude Code và Codex, thử với CLI giả. File: `rc-ai/src/cli/`. Kiểm: `cargo test -p rc-ai cli`. Đạt: tham số đúng danh sách cho phép; hủy không để lại tiến trình; lỗi không chứa lời của CLI
- [x] 4.3 Lin: engine API key, che số, kho khóa. File: `rc-ai/src/{api,mask,secrets}.rs`. Kiểm: `cargo test -p rc-ai api mask secrets` với máy chủ giả trên 127.0.0.1. Đạt: khóa không có trong lỗi hay log
- [ ] 4.4 (HOÃN, ADR-0008) Lin: Gemma, chỉ khi 1.1 đạt. File: `rc-ai/src/local/`. Kiểm: `cargo test -p rc-ai local` với bộ chạy giả. Đạt: đủ kịch bản local-model
  - Chưa tick: hoãn theo ADR-0008.

## 5. Giao diện (Pixel, dùng `rc-fake`, song song với nhóm 3 và 4)

- [x] 5.1 Pixel: khung app, câu chữ, bảng lỗi tiếng Việt. File: `rc-app/src/{app,strings,theme}.rs`. Kiểm: `cargo test -p rc-app shell`. Đạt: mọi `ErrorKind` có câu và việc làm tiếp
- [x] 5.2 Pixel: danh sách bài, làm bài, bôi căn cứ. File: `rc-app/src/practice/`. Kiểm: `cargo test -p rc-app practice`. Đạt: chữ bôi bằng trích dẫn; làm hết bằng bàn phím
- [x] 5.3 Pixel: ôn tập, thống kê, xuất và xóa dữ liệu. File: `rc-app/src/progress/`. Kiểm: `cargo test -p rc-app progress`. Đạt: có trạng thái trống và "chưa đủ dữ liệu"
- [x] 5.4 Pixel: nhập và sửa văn bản. File: `rc-app/src/import/`. Kiểm: `cargo test -p rc-app import`. Đạt: hủy được, giữ bản nháp khi lỗi
- [x] 5.5 Pixel: khu người lớn: kết nối, đồng ý, tạo, duyệt, xuất. File: `rc-app/src/adult/`. Kiểm: `cargo test -p rc-app adult`. Đạt: chưa đồng ý thì không gửi lệnh tạo; còn câu chờ thì không xuất được

## 6. Ghép và nội dung

- [ ] 6.1 Kestrel: nối app với lõi thật. File: `rc-main/src/main.rs`. Kiểm: kiểm chung, mở app tay. Đạt: làm được một bài từ đầu tới cuối
  - Chưa tick: chưa mở app thử tay làm một bài.
- [ ] 6.2 Ada: soạn 10 bài gốc và câu hỏi; ZaMin tìm giáo viên duyệt. File: `content/`. Kiểm: `cargo test -p rc-accept content`. Đạt: câu nào cũng có người duyệt và ngày; có giấy xác nhận tác giả
  - Chưa tick: chưa có giáo viên duyệt.
- [ ] 6.3 Rigel: nghiệm thu mọi kịch bản. File: `rc-accept/tests/`, `docs/qa/trace.md`. Kiểm: `cargo test -p rc-accept`. Đạt: mỗi kịch bản trong `specs/` có test hoặc bước tay được ghi
  - Chưa tick: còn kịch bản chưa có test và chưa được thử tay (xem `docs/qa/trace.md`).
- [ ] 6.4 Rigel: kiểm riêng tư và chèn lệnh. File: `rc-accept/tests/privacy.rs`, `docs/qa/privacy.md`. Kiểm: chạy app dưới công cụ xem kết nối mạng. Đạt: luồng học sinh không có kết nối; canary không lộ
  - Chưa tick: chưa xem kết nối mạng của app thật.

## 7. Phát hành

- [ ] 7.1 Lin và giáo viên: đo lại chất lượng bằng mã thật. File: `docs/qa/quality.md`. Kiểm: cùng 30 bài. Đạt: ngưỡng B1, B2; engine không đạt bị tắt
  - Chưa tick: chưa đo, cần giáo viên.
- [ ] 7.2 Kestrel: ký, công chứng, `f-app.toml`, mã kiểm, bản quay lui. File: `packaging/`. Kiểm: `codesign --verify --deep --strict <app>`, `spctl -a -vv <app>`, `cargo deny check`, `cargo audit`. Đạt: cài và gỡ sạch trên máy thứ hai
  - Chưa tick: chưa làm, cần chứng chỉ Apple và máy thứ hai.
- [ ] 7.3 ZaMin và Rigel: 5 học sinh, 2 giáo viên dùng thử, có phụ huynh đồng ý. File: `docs/qa/pilot.md`. Kiểm: danh sách việc phải tự làm được. Đạt: ít nhất 4/5 học sinh hoàn thành một bài không cần giúp
  - Chưa tick: cần người dùng thử.
- [ ] 7.4 Ada: hướng dẫn, thông báo riêng tư, danh sách giới hạn. File: `docs/`, `README.md`. Kiểm: Rigel làm theo từ máy sạch. Đạt: không bước nào thiếu
  - Chưa tick: chưa viết.
- [ ] 7.5 Rigel: báo cáo rủi ro release, trình cổng 2. File: `docs/qa/release.md`. Kiểm: đối chiếu từng dòng "Định nghĩa hoàn thành" với bằng chứng. Đạt: ZaMin ghi "duyệt release", sau đó mới merge
  - Chưa tick: chưa viết, chờ ZaMin duyệt release.
