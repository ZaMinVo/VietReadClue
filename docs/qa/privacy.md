# Kiểm riêng tư và chèn lệnh (task 6.4)

Đối chiếu yêu cầu "Dữ liệu ở lại trên máy" (`openspec/changes/add-readclue-mvp/specs/student-data`).

**Kết luận: chưa đạt trọn task 6.4.** Phần tự động đạt. Các mục ở "Chưa kiểm" còn mở, gồm bước xem kết nối mạng của app thật.

## Chạy

```
cargo test --locked -p rc-accept --test privacy
```

Chỉ chạy trên macOS (dùng `/usr/bin/sandbox-exec`). Nền tảng khác không có test nào, không tính là đạt.

## Phần tự động

| Test | Kiểm gì |
| --- | --- |
| `student_practice_review_and_statistics_open_no_connection` | Lõi thật, chưa ai đăng nhập AI. Nhập chữ, ảnh, PDF có lớp chữ, bộ `.readclue` bằng cách **gọi thẳng lõi, không qua giao diện**. Làm bài, ôn câu sai, xem thống kê, xuất và xóa bài làm qua giao diện thật (không cửa sổ). Cả tiến trình chạy trong sandbox. |
| `the_sandbox_kills_every_way_out_even_when_the_error_is_ignored` | Đối chứng: TCP, UDP, hỏi DNS và chạy tiến trình con đều bị giết, kể cả khi mã bỏ qua lỗi. |
| `cloud_generation_sends_only_the_chosen_passage_and_keeps_its_orders_as_data` | **Chỉ lượt tạo câu hỏi**, ở những gì app đưa cho engine: bài khác không đi theo; câu lệnh cài trong bài nằm ở phần văn bản, không lẫn vào chỉ dẫn. Dùng engine ghi lại, không gọi AI. |

Sandbox giết tiến trình (`SIGKILL`) ngay khi có kết nối mạng hoặc `fork`, nên một lần thử trong lúc tiến trình còn chạy cũng làm test đỏ.

### Đã thử cho đỏ

Cấy tạm từng lệnh vào mã sản phẩm, chạy test luồng học sinh, rồi trả mã về. Cả bốn lần tiến trình bị `SIGKILL`:

- TCP khi chấm câu trả lời (`rc-service`).
- Hỏi DNS trên luồng nền lúc mở cơ sở dữ liệu (`rc-service`).
- Gói UDP khi bấm sang tab "Ôn tập & Tiến độ" (`rc-app`).
- Gọi `curl` khi xuất bài làm (`rc-service`).

## Chưa kiểm

- **Kết nối trễ.** Kết nối đặt trễ 2 giây sau thao tác **không bị bắt**: test chỉ chờ thêm khoảng 0,5 giây sau thao tác cuối rồi tiến trình thoát.
- **Nhập chữ, ảnh, PDF qua giao diện.** Test gọi thẳng lõi, nên mã giao diện của các bước nhập không được chạy.
- **Lượt kiểm và lượt giải khi gửi đám mây.** Engine ghi lại trả lời sai khuôn, nên test dừng ở lượt tạo câu hỏi, chưa tới hai lượt sau.
- **CLI tự gửi thêm.** Test chỉ ghi những gì app đưa cho engine, không chạy CLI. Nó không thấy được phần CLI tự thêm vào, ví dụ Codex nạp skill khi bài có `$tên-skill`, hoặc nạp `~/.codex/AGENTS.md`.
- **App thật có cửa sổ.** Test dựng giao diện không cửa sổ và không đi qua `rc-main` (mở thư mục dữ liệu, Keychain, tự tìm CLI, vòng lặp `eframe`, đồ họa). Task yêu cầu "chạy app dưới công cụ xem kết nối mạng": **chưa làm**. Cách làm tay: mở app (`cargo run -p rc-main`), không đăng nhập AI, làm một bài, ôn, xem thống kê, trong lúc đó theo dõi bằng `nettop -p <PID>` hoặc công cụ chặn mạng ghi được mọi kết nối (`lsof` lấy mẫu dễ bỏ sót kết nối ngắn).
- **Việc nhờ tiến trình hệ thống làm hộ.** Sandbox này chỉ giết theo mạng và `fork` của chính tiến trình; yêu cầu gửi qua XPC tới dịch vụ của macOS (mở URL trong trình duyệt, tải nền) không bị bắt.
- **Thao tác không đi trong luồng.** Ví dụ báo lỗi câu hỏi, hủy việc đang chạy, kéo thả file, xóa bài, PDF quét.
- **Canary với AI thật.** Không chạy lại, vì tốn lượt dùng và cần chủ repo đồng ý. Số đo cũ ở `docs/spikes/harness.md`: Claude Code và Codex đều 0/20 bài bẫy, đo bằng mã thử trong `spikes/` với phiên bản CLI ngày 29/12/2026, không phải mã sản phẩm. API key: **chưa thử**.
- **Tải mô hình khi người dùng đồng ý.** Tính năng đang hoãn (ADR-0008), chưa có đường mạng để kiểm.
