# AGENTS.md — VietReadClue

Luyện đọc hiểu tiếng Việt cho học sinh lớp 6–9. App macOS viết bằng Rust và egui.

## Lệnh

Toolchain theo `rust-toolchain.toml`. Chạy đủ trước khi mở PR:

```
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo deny check
cargo audit
```

Cần `cargo-deny` 0.22.3 và `cargo-audit` 0.23.0, cùng bản với CI.

Lệnh khác:

- Chạy app: `cargo run -p rc-main`
- Chạy giao diện với dữ liệu giả: `cargo run -p rc-app --example fake --features fake`
- Chụp ảnh giao diện: `cargo test -p rc-app --test visual_capture -- --ignored`
- Test gọi Codex thật (`crates/rc-accept/tests/codex_real.rs`) để `ignored`. Tốn lượt dùng, chỉ chạy khi chủ repo đồng ý.

## Cấu trúc

| Thư mục | Vai trò |
| --- | --- |
| `crates/rc-contract` | Kiểu dữ liệu và trait dùng chung giữa các tầng |
| `crates/rc-core` | Logic thuần: định dạng bộ câu hỏi, bộ lọc, mức, lịch ôn, thống kê |
| `crates/rc-import` | Đọc file, PDF và ảnh trên macOS |
| `crates/rc-ai` | Gọi AI (CLI và API), che số trước khi gửi, khóa trong Keychain |
| `crates/rc-service` | Lõi nghiệp vụ, SQLite, bài có sẵn |
| `crates/rc-app` | Giao diện egui |
| `crates/rc-main` | Ghép giao diện với lõi, tạo file chạy |
| `crates/rc-fake` | Bản giả theo hợp đồng, dùng cho test |
| `crates/rc-accept` | Test nghiệm thu |
| `content/` | Bài đọc và câu hỏi kèm sẵn |
| `spikes/` | Mã thử, không thuộc workspace |

`rc-app` chỉ nói chuyện với lõi qua `rc-contract`. Test đặt trong `tests/` của từng crate hoặc module `#[cfg(test)]`.

## Quy trình

- Không push thẳng vào `main`: làm trên nhánh, mở PR. Huy tự review và merge khi CI xanh ở commit mới nhất, không xung đột, đã tự kiểm. Release và duyệt đặc tả trước khi viết mã vẫn do ZaMin.
- `docs/plans/` và `docs/decisions/` nằm ở nhánh `docs/mvp-plan`, **không** đưa lên `main`.
- Thêm thư viện ngoài danh sách đã duyệt (ADR-0008 và mục 6 kế hoạch MVP) phải hỏi trước.
- GitHub Actions phải ghim theo commit SHA đầy đủ, quyền tối thiểu.
- Không làm yếu kiểm tra bắt buộc để cho qua. Job `check` đang là check bắt buộc của `main`, không đổi tên.
- Repo công khai: không đưa tài liệu nội bộ, secrets hay dữ liệu học sinh lên.
- Secrets và dữ liệu học sinh: xem `SECURITY.md`.

## Đặc tả trước khi viết mã (OpenSpec)

OpenSpec 2.4.2 chỉ dùng khi phát triển, không nằm trong app. Cần Node 24. Chạy từ gốc repo:

```
npm ci --ignore-scripts --prefix .github/openspec
OPENSPEC_TELEMETRY=0 .github/openspec/node_modules/.bin/openspec validate --all --strict
```

Đặc tả hiện hành ở `openspec/specs/`, thay đổi đang làm ở `openspec/changes/`.

1. Đổi hành vi thì tạo một change. Tên bắt đầu bằng động từ (ví dụ `add-...`, `fix-...`), nhánh đặt cùng tên.
2. ZaMin duyệt đặc tả trước khi viết mã.
3. Người kiểm thử viết test theo Scenario. Người viết mã không sửa các test đó.
4. Chạy lệnh validate ở trên trước khi mở PR.
5. Sau khi merge thì archive change.

- Lỗi nhỏ không đổi đặc tả: đặt `skip_specs: true` trong `.openspec.yaml` của change.
- Không viết đặc tả bù cho toàn bộ app; chỉ viết khi có change chạm tới.

`package.json` trong `.github/openspec/` ép `tar` 8.1.9 vì bản OpenSpec này kéo theo `tar` 7 có cảnh báo bảo mật. Mới kiểm lệnh `validate` với bản ép; các lệnh cài skill của OpenSpec chưa kiểm.
