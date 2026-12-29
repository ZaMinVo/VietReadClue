# ADR-0003: Engine trong MVP

**Trạng thái:** Đề xuất, khác với đề xuất trong proposal · **Người chốt:** ZaMin

**Bối cảnh.** Proposal muốn bốn cách: Claude Code, Codex, gói ChatGPT, API key. Mỗi cách thêm việc đo chất lượng, bảo mật và điều khoản.

**Đề xuất.** Làm Claude Code, Codex và API key Anthropic. Để gói ChatGPT ngoài P0 cho tới khi OpenAI nhận ReadClue: trang trợ giúp đọc ngày 29/12/2026 nói đợt đầu chỉ mở cho một nhóm đối tác, bên thương mại phải điền đơn. Codex vẫn cho người có gói ChatGPT một đường dùng.

**Điều khoản cần hỏi.** Tài liệu Anthropic cho người dùng tự đăng nhập vào Claude Code nguyên bản, nhưng cấm bên thứ ba chuyển yêu cầu qua gói Free/Pro/Max thay người dùng, và chạy Claude Code trong sản phẩm phải theo Commercial Terms. ReadClue gọi `claude -p` nằm sát ranh giới này; cần VietSoft hỏi Anthropic. Điều khoản Codex cho cách dùng này chưa xác minh.

**Hệ quả.** Mỗi engine có công tắc khi đóng gói. Engine chưa rõ điều khoản hoặc không đạt B2 thì tắt. Chỉ API key là đường ít vướng nhất.
