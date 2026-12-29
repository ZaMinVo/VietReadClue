# ADR-0002: Chạy Gemma bằng gì

**Trạng thái:** Đề xuất, chờ kết quả bước thử B1 · **Người chốt:** Ada trình, ZaMin duyệt

**Bối cảnh.** Học sinh không nên phải cài Ollama hay LM Studio. Chưa có số đo trên Mac M1 8 GB.

**Đề xuất.** Thử LiteRT-LM trước, qua C API của Google (v0.21.0 có bản đóng sẵn cho Mac và có lệnh hủy). Thử llama.cpp (`llama-cpp-2`) khi LiteRT-LM không đạt. Chọn theo chất lượng, thời gian, bộ nhớ, rồi mới tới cỡ bộ cài.

**Lựa chọn khác.** Gọi Ollama: chỉ dùng để so sánh khi đo. Crate `litert-lm` trên crates.io: của bên thứ ba, cập nhật lần cuối 11/2025, không dùng.

**Hệ quả.** Nếu bộ chạy làm sập app hoặc giữ bộ nhớ, cho nó vào tiến trình con. Cả hai không đạt thì bản đầu không có Gemma và không có tạo câu hỏi khi mất mạng.
