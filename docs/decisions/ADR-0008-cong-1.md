# ADR-0008: Duyệt kế hoạch (cổng 1) và hoãn Gemma

**Trạng thái:** Đã chốt 29/12/2026 · **Người chốt:** ZaMin

**Lời ZaMin:** "Theo đề xuất, chưa cần test Gemma".

**Ada hiểu là:**
- Duyệt kế hoạch MVP và các đề xuất Q1, Q4–Q11 (gồm Rust + egui, ADR-0001 đến 0007, danh sách thư viện ở mục 6).
- Q3: chưa có Spec 49 yêu cầu, làm luồng lõi.
- Hoãn Gemma: bỏ bước 1.1 và 4.4, không tải mô hình. Năng lực `local-model` không thuộc đợt này; ADR-0002 treo.
- Các bước thử B2–B5 chạy song song với phần nền. `rc-ai` (nhóm 4) chỉ viết sau khi B2 có kết quả.

**Còn mở:** giáo viên chấm (Q2), người hỏi điều khoản hãng AI (Q7), M1 8 GB (chỉ cần khi làm lại Gemma).

**Hệ quả:** không có tạo câu hỏi khi mất mạng. Người lớn chưa đăng nhập thì chỉ có bài kèm sẵn và file nhận được.

## Bổ sung 29/12/2026: giấy phép phụ thuộc (Ada quyết)

Cho phép thêm ISC, BSD-3-Clause, CDLA-Permissive-2.0, OFL-1.1, Ubuntu-font-1.0 trong `deny.toml`, chỉ thêm khi thư viện đầu tiên cần tới. Đến từ `ureq`/`rustls`, `libloading`, `webpki-roots` và phông mặc định của `egui`. Bản phát hành phải kèm thông báo giấy phép.
