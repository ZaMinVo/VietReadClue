# Kiểm riêng tư và chèn lệnh (task 6.4)

Đối chiếu yêu cầu "Dữ liệu ở lại trên máy" (`openspec/changes/add-readclue-mvp/specs/student-data`).

**Kết luận: chưa đạt trọn task 6.4.** Phần tự động đạt. App thật mở và để yên đã được xem kết nối mạng; **lúc làm bài chưa đo**. Các mục ở "Chưa kiểm" còn mở.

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

## App thật: mở và để yên (02/01/2027)

Bản release của `rc-main` dựng từ `59f3a33` (`cargo build --release --locked -p rc-main`), macOS 15.6.1 trên arm64. Mỗi app
chạy với `env -i`, chỉ có `HOME` tạm (trống), `USER`, `TMPDIR`. Không đăng nhập, không gọi AI, **không thao tác gì
trong app**. Chạy song song từ 16:40:10 đến 16:45:40 (giờ Việt Nam); cả hai có cửa sổ 1080×768 hiện trên màn hình
lúc giây thứ 8 và còn chạy ở 05:30, rồi được tắt bằng `kill <PID>` (mã thoát 143).

| PID | Cách xem | Kết quả |
| --- | --- | --- |
| 96155 | `nettop -x -n -L 0 -s 1 -p 96155` (300 mẫu); `lsof -nP -a -i -p <PID và con>` và `ps` tìm tiến trình con, lặp với quãng nghỉ 0,2 giây (1272 lần) | Không có dòng kết nối nào trong `nettop` hay `lsof`; không thấy tiến trình con |
| 96156 | `sandbox-exec` với `(deny network*)` và `(deny process-fork)`, cả hai kèm `SIGKILL` (cùng hồ sơ với test tự động) | Không bị giết: không thử mở mạng, không `fork` trong suốt 5 phút 30 giây |

Đối chứng trước khi đo:

- Một chương trình thử giữ kết nối TCP nội bộ 4 giây: `nettop` và `lsof` đều thấy. Ba kết nối mở rồi đóng ngay:
  **cả hai công cụ đều bỏ sót**. Vì vậy riêng dòng PID 96155 không loại được kết nối ngắn.
- Dưới cùng hồ sơ sandbox, một lần gọi `connect` tới `127.0.0.1` bị giết (mã thoát 137).

Một lượt trước (PID 89865, 89866) không tính: cửa sổ bị đóng sau khoảng 68 và 41 giây (nhật ký hệ thống ghi đóng cửa
sổ rồi thoát bình thường). Trong thời gian đó cũng không thấy kết nối.

**Không suy ra được:** làm bài, ôn, xem thống kê, khu người lớn (nơi app hỏi trạng thái CLI và Keychain), và việc nhờ
dịch vụ macOS làm hộ qua XPC.

### Lúc làm bài: chưa đo

Cần người bấm; máy đo không tự thao tác app. Các bước:

1. Ở gốc repo: `cargo build --release --locked -p rc-main`.
2. Chạy trong sandbox với `HOME` tạm, ghi lại giờ bắt đầu:

   ```
   t="$(mktemp -d)"
   env -i HOME="$t" USER="$USER" TMPDIR="$TMPDIR" sandbox-exec \
     -p '(version 1)(allow default)(deny network* (with send-signal SIGKILL))(deny process-fork (with send-signal SIGKILL))' \
     target/release/rc-main; echo "exit=$?"
   ```

3. Làm một bài đọc kèm sẵn, trả lời sai ít nhất một câu, ôn câu sai, mở "Ôn tập & Tiến độ". Chỉ đi các màn hình của
   học sinh: khu người lớn có thể chạy CLI, và sandbox sẽ giết app vì `fork` chứ không phải vì mạng.
4. Sau ít nhất 5 phút, đóng cửa sổ. `exit=0` là không thử mở mạng, không `fork`. `exit=137` là app bị giết: ghi lại
   thao tác cuối cùng.
5. Ghi ngày, người làm, thời gian và mã thoát vào đây, rồi xóa thư mục `"$t"`.

## Chưa kiểm

- **Kết nối trễ.** Kết nối đặt trễ 2 giây sau thao tác **không bị bắt**: test chỉ chờ thêm khoảng 0,5 giây sau thao tác cuối rồi tiến trình thoát.
- **Nhập chữ, ảnh, PDF qua giao diện.** Test gọi thẳng lõi, nên mã giao diện của các bước nhập không được chạy.
- **Lượt kiểm và lượt giải khi gửi đám mây.** Engine ghi lại trả lời sai khuôn, nên test dừng ở lượt tạo câu hỏi, chưa tới hai lượt sau.
- **CLI tự gửi thêm.** Test chỉ ghi những gì app đưa cho engine, không chạy CLI. Nó không thấy được phần CLI tự thêm vào, ví dụ Codex nạp skill khi bài có `$tên-skill`, hoặc nạp `~/.codex/AGENTS.md`.
- **App thật có cửa sổ.** Test dựng giao diện không cửa sổ và không đi qua `rc-main` (mở thư mục dữ liệu, Keychain, tự tìm CLI, vòng lặp `eframe`, đồ họa). Task yêu cầu "chạy app dưới công cụ xem kết nối mạng": mới đo lúc mở và để yên (mục trên); **lúc làm bài chưa đo**.
- **Việc nhờ tiến trình hệ thống làm hộ.** Sandbox này chỉ giết theo mạng và `fork` của chính tiến trình; yêu cầu gửi qua XPC tới dịch vụ của macOS (mở URL trong trình duyệt, tải nền) không bị bắt.
- **Thao tác không đi trong luồng.** Ví dụ báo lỗi câu hỏi, hủy việc đang chạy, kéo thả file, xóa bài, PDF quét.
- **Canary với AI thật.** Không chạy lại, vì tốn lượt dùng và cần chủ repo đồng ý. Số đo cũ ở `docs/spikes/harness.md`: Claude Code và Codex đều 0/20 bài bẫy, đo bằng mã thử trong `spikes/` với phiên bản CLI ngày 29/12/2026, không phải mã sản phẩm. API key: **chưa thử**.
- **Tải mô hình khi người dùng đồng ý.** Tính năng đang hoãn (ADR-0008), chưa có đường mạng để kiểm.
