## Context

`mask_passage` ghép các nhóm chữ số cạnh nhau rồi che đoạn trông giống số điện thoại hoặc số định danh. `joins` chỉ nhận `/` và `,` khi viết liền, nên `0912 / 345 / 678` bị tách thành ba số ngắn. Đã chạy hàm hiện tại (`d0a6ba8`): mọi ví dụ "phải che" trong spec có dấu ngăn mới đều ra 0 số bị che.

## Goals / Non-Goals

**Goals:** che thêm các dấu ngăn hay gặp, giữ số byte để `Span` khớp bài gốc.

**Non-Goals:** bắt mọi cách cố tình giấu số. Che số vẫn chỉ là lớp phụ sau bước người lớn xem trước.

## Decisions

### Hai loại dấu ngăn

- **Dấu cũ** (khoảng trắng, `.`, `-`, các loại gạch, ngoặc tròn; `/` và `,` viết liền): giữ luật hiện tại, thêm khoảng trắng U+2000–U+200A.
- **Dấu mới**: một dấu trong `/ , ; : | \ _ ~ * · •` với tối đa 2 khoảng trắng mỗi bên; hoặc một lần xuống dòng (`\n` hay `\r\n`) với tối đa 2 khoảng trắng mỗi bên.
- **Ký tự ẩn** (U+200B, U+200C, U+200D, U+2060, U+FEFF, U+00AD): coi như không có khi ghép số, nhưng vẫn giữ trong chữ gửi đi.

Một số có thể trộn hai loại dấu. Đoạn có ít nhất một dấu mới thì chỉ che khi đủ cả hai điều kiện:

1. Hai nhóm chữ số cạnh dấu mới đều có ít nhất 3 chữ số. Ngoại lệ: mã nước `84` đứng đầu.
2. Toàn đoạn đúng một dạng:
   - di động: `0`, rồi `3`, `5`, `7`, `8` hoặc `9`, tổng 10 chữ số;
   - cố định: `02`, tổng 11 chữ số;
   - như trên nhưng thay `0` đầu bằng `84`, có hoặc không có `+`.

Kết quả là hợp của luật cũ và luật mới, nên không làm sót số đang được che.

### Vì sao không chỉ nới `joins`

Luật cũ che cả dãy 9 hoặc 12 chữ số bất kỳ. Nới dấu ngăn cho luật đó thì `100 / 200 / 300` và `1945, 1954, 1975` sẽ bị che nhầm.

## Risks / Trade-offs

- Mã số trùng đúng dạng điện thoại vẫn bị che, ví dụ `Mã 0350 / 120 / 450`. Chấp nhận: AI mất vài chữ số, bài gốc không đổi.
- Các trường hợp ở mục "Không làm" vẫn có thể lọt; người lớn phải đọc bản xem trước.
- Quy tắc đã thử bằng bản nháp ngoài repo trên các ví dụ trong spec; mã Rust chưa viết.

## Migration Plan

Không có dữ liệu cần chuyển. Quay lại bằng cách revert commit.
