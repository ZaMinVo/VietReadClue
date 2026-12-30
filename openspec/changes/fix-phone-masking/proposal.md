## Why

App che số điện thoại trước khi gửi bài cho hãng AI, nhưng chỉ nhận một số dấu ngăn. Số viết kiểu `0912 / 345 / 678` hiện được gửi nguyên. Chữ lấy từ PDF hoặc ảnh cũng hay có xuống dòng và ký tự ẩn giữa số.

## What Changes

- Nhận thêm các dấu ngăn: `/` và `,` có khoảng trắng, `;` `:` `|` `\` `_` `~` `*` `·` `•`, một lần xuống dòng, các khoảng trắng Unicode và ký tự ẩn.
- Với dấu ngăn mới, chỉ che khi chữ số đúng dạng số điện thoại Việt Nam, để không che nhầm ngày tháng, năm hay danh sách.
- Những gì đang che vẫn che.

Không làm:

- Không che tên, địa chỉ, email.
- Không nới số căn cước sang dấu ngăn mới: `001 / 204 / 012 / 345` giống một danh sách số.
- Không che số viết từng cặp với dấu ngăn mới (`09 / 12 / 34 / 56 / 78`), vì giống ngày hoặc danh sách; số viết bằng chữ; chữ số toàn chiều rộng (`０９１２`); tổng đài như `1900 1234`.
- Không sửa các chỗ đang che nhầm sẵn, như `100 000 000` hay `1945 - 1954 - 1975`.

## Capabilities

### New Capabilities

- `outbound-number-masking`: các cách viết số điện thoại phải che trước khi gửi, và các số thường phải giữ.

### Modified Capabilities

Không có. Yêu cầu "Chỉ gửi bài đọc đã che số" của `add-readclue-mvp` giữ nguyên; change này nói rõ thêm cách viết.

## Impact

- Mã: chỉ `crates/rc-ai/src/mask.rs`. Chữ ký `mask_passage(&str) -> (String, u32)` không đổi, nên `rc-service` và giao diện không phải sửa. Không thêm thư viện.
- Dữ liệu gửi ra ngoài: ít hơn trước. Bản xem trước dùng chung hàm che nên khớp với phần gửi.
- Dữ liệu học sinh, chấm điểm, file `.readclue`: không. Bài lưu trên máy vẫn giữ số gốc.
- Nội dung thông báo đồng ý không đổi về nghĩa, nên không tăng `CONSENT_NOTICE_VERSION`.
