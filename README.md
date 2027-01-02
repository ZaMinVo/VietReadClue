# VietReadClue

Luyện đọc hiểu tiếng Việt cho học sinh lớp 6–9. App macOS, học sinh làm bài không cần mạng hay tài khoản.

**Chưa phát hành.** Chưa có bản tải về, chưa ký và công chứng, chưa được giáo viên duyệt bài.
Đọc [giới hạn đã biết](docs/gioi-han.md) trước khi dùng với học sinh.

## Chạy từ mã nguồn

Cần macOS (mới thử trên macOS 15), Command Line Tools của Xcode (`xcode-select --install`) và
[rustup](https://rustup.rs). Đúng bản Rust được cài theo `rust-toolchain.toml`.

```
git clone https://github.com/ZaMinVo/VietReadClue.git
cd VietReadClue
cargo run --locked -p rc-main
```

Lần đầu phải tải thư viện và biên dịch nên mất vài phút.

## Tài liệu

- [Hướng dẫn sử dụng](docs/huong-dan.md)
- [Quyền riêng tư](docs/rieng-tu.md)
- [Giới hạn đã biết](docs/gioi-han.md)

Quy tắc phát triển ở [AGENTS.md](AGENTS.md), báo lỗ hổng theo [SECURITY.md](SECURITY.md).
