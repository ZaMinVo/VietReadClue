# Kế hoạch: ReadClue theo tổ chức và ràng buộc của VietExam

Trạng thái: ZaMinVo ĐÃ DUYỆT ngày 29/12/2026 (cổng 1). Đặc tả của việc 2 và 3 còn phải duyệt trước khi viết mã.

Đã làm: đẩy mã lên GitHub; `docs/plans`, `docs/decisions` ở nhánh `docs/mvp-plan`; bảo vệ `main` (PR, `check` xanh, áp cả admin, cấm force-push và xoá nhánh).

Không làm: đổi cấu trúc mã (`crates/` đã tách lớp sẵn), viết đặc tả bù cho toàn app, deploy web.

| # | Việc | Người | File được sửa | Nghiệm thu | Kiểm |
|---|---|---|---|---|---|
| 1 | Khung quy trình | An, Bảo kiểm | AGENTS.md, CLAUDE.md, SECURITY.md, .github/, .gitignore, openspec/config.yaml, openspec/specs/ | Đủ lệnh, cấu trúc, quy trình spec trước như VietExam; CI kiểm OpenSpec bằng bản ghim, chỉ dùng khi phát triển | CI xanh |
| 2 | Chỉ khu người lớn xoá được bài kèm sẵn | Hùng chốt API, rồi Trang; Bảo viết test | openspec/changes/, crates/ | Có change được duyệt trước khi viết mã; học sinh không xoá được | cargo test --workspace |
| 3 | Che nốt số điện thoại viết kiểu `0912 / 345 / 678` | Hùng; Bảo viết test | openspec/changes/, crates/rc-ai, rc-service | Các cách viết còn sót đều bị che, không che nhầm số thường | cargo test --workspace |
| 4 | Bấm thử app thật trên macOS | Bảo | docs/qa/ | Danh sách lỗi có bước tái hiện | Ảnh chụp |

Thứ tự: 1, rồi 2 và 3 (tuần tự vì cùng đụng rc-service), rồi 4. Dừng khi cần thêm thư viện vào app.

Vẫn chặn phát hành ngoài kế hoạch này: giáo viên chưa duyệt 10 bài.
