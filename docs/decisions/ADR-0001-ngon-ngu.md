# ADR-0001: Ngôn ngữ và giao diện

**Trạng thái:** Đề xuất · **Người chốt:** ZaMin · 29/12/2026

**Bối cảnh.** VietSoft dùng Rust. Swift hợp Mac hơn và dễ lên iPhone. Windows là đích sau.

**Đề xuất.** Rust + egui, với điều kiện bước thử B3 đạt: gõ Telex/VNI, bôi nhiều dòng, dùng được bằng bàn phím và VoiceOver.

**Lựa chọn khác.** SwiftUI: bộ gõ, OCR và PDF có sẵn trong hệ thống, nhưng phải viết lại giao diện cho Windows và không dùng chung được với các app VietSoft.

**Hệ quả.** OCR và PDF phải gọi thư viện macOS qua `unsafe`, gom vào một crate. Lõi tách khỏi giao diện, nên nếu B3 không đạt thì đổi sang SwiftUI chỉ bỏ phần giao diện, lõi Rust vẫn dùng được.
