Chỉ bắt đầu sau khi ZaMin duyệt đặc tả. Test viết theo Scenario, do người kiểm thử viết; người viết mã không sửa test đó. "Kiểm chung" là các lệnh cargo trong `AGENTS.md`.

## 1. Hợp đồng

- [x] 1.1 Hùng: thêm `source` vào `DocumentSummary`, điền ở `rc-service` và `rc-fake`; ghi điều kiện khu người lớn vào chú thích `DeleteDocument` và `ImportSet`. Kiểm: `cargo test --locked --workspace`. Đạt: hành vi chưa đổi, test cũ xanh

## 2. Test

- [x] 2.1 Bảo: test lõi cho mọi Scenario về xóa và nhập file. File: `crates/rc-service/tests/`. Đạt: test của hành vi mới đỏ đúng lý do
- [x] 2.2 Bảo: thêm kiểm tra xóa bài kèm sẵn vào bộ test hợp đồng để `rc-fake` và lõi thật cùng theo. File: `crates/rc-accept/src/contract.rs`
- [x] 2.3 Bảo: cho `skip_bundled` và ba test cũ trong `crates/rc-service/tests/bundled.rs` vào khu người lớn trước khi xóa; giữ nguyên điều chúng kiểm
- [x] 2.4 Bảo: test giao diện cho các Scenario về nút xóa, bước xác nhận và thông báo nhập. File: `crates/rc-app/tests/`

## 3. Lõi

- [x] 3.1 Hùng: chặn xóa bài kèm sẵn ngoài khu người lớn ở `rc-service` và `rc-fake`. Đạt: test xóa ở 2.1 và 2.2 xanh
- [x] 3.2 Hùng: bỏ tự duyệt trong `import_set`, trả `AdultRequired` theo design. Đạt: test nhập file ở 2.1 xanh, `reimport_*` cũ vẫn xanh

## 4. Giao diện

- [ ] 4.1 Trang: nút xóa, bước xác nhận và thông báo nhập theo mục "Giao diện" của design. File: `crates/rc-app/src/{import,adult}/mod.rs`, `app.rs`. Đạt: test ở 2.4 xanh

## 5. Kiểm cuối

- [ ] 5.1 Bảo: kiểm chung, `openspec validate --all --strict`, bấm thử xóa ở hai khu trên app thật
