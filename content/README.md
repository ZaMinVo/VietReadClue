# Bài có sẵn (bản nháp, task 6.2, ADR-0006)

**Toàn bộ bài đọc, câu hỏi, đáp án, giải thích và căn cứ ở đây do AI (bot, Claude Sonnet 5.6) soạn.
Chưa giáo viên nào duyệt. Không phát hành, không đưa cho học sinh.**

- `drafts/`: 10 bài gợi ý cho lớp 6–9, mỗi bài 9 câu (3 nhận biết, 3 thông hiểu, 3 vận dụng).
- `ban-doc-giao-vien.md`: bản để giáo viên đọc và ghi nhận xét.

## Vì sao chưa phải tệp `.readclue`

Định dạng `.readclue` bản 1 chỉ có trạng thái `human_review: "all_approved"` và bắt buộc `reviewed_on`,
không diễn tả được "chờ giáo viên duyệt". App cũng coi mọi tệp nhập được là đã duyệt.
Vì vậy các tệp `*.draft.json` đúng cấu trúc `.readclue` nhưng cố ý thiếu hai trường đó,
nên app từ chối nhập. Định dạng không bị thay đổi.

Chỉ sau khi giáo viên đã duyệt **mọi câu** của một bài mới thêm hai trường này vào `provenance`
(ngày duyệt thật) và đổi tên tệp thành `.readclue`. Sửa bài đọc thì phải tính lại `sha256`
và vị trí byte của căn cứ.

## Việc giáo viên cần xem

- Dữ kiện khoa học ở bài 1, 4, 5, 6 (chưa được người kiểm chứng độc lập).
- Độ khó, mức của từng câu, phương án nhiễu, và nội dung có hợp lứa tuổi không.

Kiểm cấu trúc: `cargo test -p rc-accept content`.
