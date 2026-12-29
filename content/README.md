# Bài có sẵn (task 6.2, ADR-0006)

**Bài đọc, câu hỏi, đáp án, giải thích và căn cứ ở đây do AI (bot, Claude Sonnet 5.6) soạn.
ZaMinVo xác nhận duyệt cả 10 bài, 90 câu ngày 29/12/2026. Đây không phải xác nhận của giáo viên:
chưa có giáo viên nào được ghi nhận là đã duyệt.**

- `sets/`: 10 tệp `.readclue` gợi ý cho lớp 6–9, mỗi bài 9 câu (3 nhận biết, 3 thông hiểu, 3 vận dụng).
- `ban-doc-giao-vien.md`: bản để đọc và ghi nhận xét.

`human_review: "all_approved"` và `reviewed_on: "2026-12-29"` trong mỗi tệp ghi lại lần duyệt nói trên.
Định dạng không ghi được ai duyệt. Tệp nhập vào app được coi là đã duyệt, học sinh thấy được.

## Còn chưa kiểm

- Dữ kiện ở bài 1, 4, 5, 6 chưa được đối chiếu nguồn độc lập.
- ADR-0006 yêu cầu giáo viên duyệt từng câu; việc đó chưa được ghi nhận.
- Bài đã đóng vào app làm bài có sẵn, nhưng chưa được bấm thử trên app thật.

Sửa bài đọc thì phải tính lại `sha256` và vị trí byte của căn cứ, và duyệt lại câu bị ảnh hưởng.

Kiểm cấu trúc: `cargo test -p rc-accept content`.
