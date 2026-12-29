# Bước thử B3: egui trên macOS (task 1.3)

Đo ngày 29/12/2026 trên Mac M4 16 GB, macOS 15.6.1, Rust 1.101.0, `eframe`/`egui`/`egui_kittest` 0.38.1.
Mã bỏ đi (dự án độc lập ngoài workspace gốc): `spikes/egui/`.

## Kết luận tổng thể

**Chưa đủ để chốt ADR-0001** (cần ZaMin thử tay 3 mục cần người thật trong < 10 phút bên dưới).
Các phần kiểm tự động được đều **đạt** sau khi nạp phông tiếng Việt; chưa thấy rào cản kỹ thuật nào ở `egui 0.38.1` buộc phải đổi sang SwiftUI ngay.

| Tiêu chí B3 | Kết quả | Bằng chứng / Ghi chú |
|---|---|---|
| Phông chữ tiếng Việt mặc định (`Ubuntu-Light`) | **Không đạt (nếu không nạp phông)** | `epaint 0.38.1` **panic** vì thiếu glyph `ọ` (`U+1ECD`) khi chỉ có `["Ubuntu-Light", "egui-icons"]`. Cần nạp phông tiếng Việt (`Be Vietnam Pro` OFL hoặc phông hệ thống). Sau khi nạp `/System/Library/Fonts/Supplemental/Arial.ttf`, toàn bộ dấu chồng (`ẫ ệ ổ ữ đ Đ`) hiển thị rõ. |
| Gõ Telex (bộ gõ thật macOS / EVKey / OpenKey) | **Chưa thử** | Cần người thật gõ. Mới thử giả lập sự kiện `ImeEvent::Preedit` + `Commit` → ra đúng `"tiếng Việt đường người"`, không mất/lặp chữ. Xem [tab1-ime.png](../../spikes/egui/screenshots/tab1-ime.png). |
| Gõ VNI (bộ gõ thật macOS / EVKey / OpenKey) | **Chưa thử** | Cần người thật gõ bằng bộ gõ VNI (xem danh sách thao tác tay bên dưới). |
| Bôi chọn nhiều dòng (kéo chuột / Shift + mũi tên) | **Đạt phần tô sáng căn cứ; chưa thử kéo chuột tay** | Tô sáng câu căn cứ 2 dòng trên `TextEdit::multiline` khớp đúng 1 lần, hiển thị đúng. Kéo chuột bôi chọn + `Cmd+C` cần ZaMin xác nhận tay. Xem [tab2-passage-1500.png](../../spikes/egui/screenshots/tab2-passage-1500.png). |
| Văn bản 1.500 từ | **Đạt** | Văn bản mẫu **1.530 từ** (9.157 byte UTF-8) vẽ mượt trong `ScrollArea` + `TextEdit::multiline`. Đo 10 khung hình (bản `debug`, M4): **trung vị 1,32 ms, cao nhất 1,44 ms**. |
| Bàn phím (Tab / Space / Enter) | **Đạt** | `egui_kittest`: focus radio B → nhấn `Space` chọn đáp án → `Tab` sang `Nộp bài` → `Enter` nộp bài thành công (`selected=Some(1) submitted=true`). Xem [tab3-quiz-voiceover.png](../../spikes/egui/screenshots/tab3-quiz-voiceover.png). |
| VoiceOver (nghe đọc thật) | **Chưa thử** | Cần người thật bật VoiceOver (`Cmd+F5`) để nghe. Phần cây **AccessKit** đã kiểm tự động: `egui_kittest` tìm thấy đủ nhãn đề bài, 4 đáp án, nút `Nộp bài`, phản hồi và đoạn căn cứ. |

## Lệnh đã chạy và kết quả

```bash
cd spikes/egui
cargo build                  # exit 0 (1.96s sau khi sửa API egui 0.38.1)
cargo test -- --nocapture    # exit 0: 2/2 unit test + 3/3 b3_checks (tổng 5/5 đạt)
```

Số đo in ra từ `cargo test -- --nocapture`:
- `B3_MEASURE passage_words=1530 frames=10 median_ms=1.32 max_ms=1.44`
- `B3_MEASURE synthetic_ime_result="tiếng Việt đường người"`
- `B3_MEASURE keyboard_selected=Some(1) submitted=true`

## Phát hiện kỹ thuật cho `rc-app` (`egui 0.38.1`)

1. **Bắt buộc đóng kèm hoặc nạp phông tiếng Việt**: `eframe 0.38.1` bật mặc định `system_fonts`, nhưng trong môi trường không có nó (như `egui_kittest` hoặc Linux/Windows tối giản), `Ubuntu-Light` mặc định làm **`epaint` panic** ngay khi gặp `ọ`. `rc-app` cần nhúng `Be Vietnam Pro` (OFL) ngay từ task 5.1.
2. **Thay đổi API ở `egui 0.38.1`** (lưu ý khi viết `rc-app`):
   - `eframe::App::ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame)` thay cho `update(&mut self, ctx, frame)`.
   - `egui::Panel::top(...)` / `Panel::bottom(...)` và `CentralPanel::default().show(ui, ...)` nhận `&mut Ui`.
   - `TextEdit::frame(egui::Frame::NONE)` thay cho `.frame(false)`.
   - `cursor_range.primary.index` có kiểu `CharIndex(pub usize)` (truy cập `.0`).
   - `ImeEvent::Preedit` là struct variant `{ text, active_range_chars }`.
3. **Chi tiết giao diện cần chỉnh ở `rc-app`**: hộp nền vàng tô sáng căn cứ bằng `TextFormat::background` hơi sát dòng kế tiếp (xem `tab2-passage-1500.png`); nên tăng khoảng cách dòng (`line_height`) và dùng nền sáng có độ tương phản cao cho học sinh.

## Danh sách thao tác tay cho ZaMin (< 10 phút)

Chạy app thử:

```bash
cd spikes/egui
. "$HOME/.cargo/env"
cargo run
```

1. **Gõ Telex (2 phút)** — Ở tab `1. Gõ Telex/VNI`:
   - Bấm **Xóa ô gõ**, chuyển bộ gõ sang **Telex** (bộ gõ macOS hoặc EVKey/OpenKey).
   - Gõ nhanh: `tieengs Vieetj dduwowngf phoos, nguwowfi ddocj hieeur.`
   - Ghi nhận: có mất/lặp chữ hoặc nhảy con trỏ không? Nhật ký `IME:`/`Text:` có hiện sự kiện không?
   - Chụp màn hình kết quả (nếu lỗi).

2. **Gõ VNI (2 phút)** — Vẫn ở tab 1:
   - Chuyển bộ gõ sang **VNI**, xuống dòng.
   - Gõ nhanh: `tie61ng Vie65t d9u7o72ng pho61, ngu7o72i d9o5c hie63u.`
   - Ghi nhận: có mất/lặp chữ hoặc dính dấu vào chữ sau không?

3. **Bôi chọn nhiều dòng & cuộn 1.500 từ (2 phút)** — Chuyển sang tab `2. Bôi chọn & 1.500 từ`:
   - Kéo chuột bôi chọn ít nhất 3 dòng văn bản (từ giữa dòng đầu qua dòng thứ ba).
   - Kiểm tra nhãn `Vùng đang bôi: byte ...` có hiện đúng đoạn chữ vừa bôi không.
   - Bấm `Cmd+C`, dán vào TextEdit/Notes xem có đúng nguyên văn, không mất dấu không.
   - Cuộn nhanh từ đầu đến cuối văn bản: có giật không?

4. **Bàn phím & VoiceOver (3 phút)** — Chuyển sang tab `3. Câu hỏi & VoiceOver`:
   - Bật VoiceOver (`Cmd+F5`).
   - Dùng `Tab` hoặc `VO+Mũi tên phải` đi qua đề bài, 4 đáp án A–D, nút `Nộp bài`.
   - Ghi nhận: VoiceOver có đọc rõ câu hỏi tiếng Việt, trạng thái chọn của nút radio, nút `Nộp bài` và đoạn căn cứ sau khi nộp không?
   - Tắt VoiceOver (`Cmd+F5`), đóng cửa sổ app.

## Giới hạn của đợt đo tự động

- Chưa mở cửa sổ macOS thật (phiên này không có quyền điều khiển desktop).
- Sự kiện IME giả lập không phản ánh đủ cách bộ gõ macOS thật tương tác với `winit` (như backspace-to-replace của EVKey/OpenKey).
- Số đo khung hình trên M4 16 GB ở chế độ `debug`, chưa đo trên M1 8 GB hay bản `release`.
