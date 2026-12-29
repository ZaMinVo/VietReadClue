# Chạy thật luồng tạo câu hỏi bằng Codex

Ngày 29/12/2026, macOS (Darwin 24.6.0), codex-cli 0.180.0 tại `/opt/homebrew/bin/codex`, mã ở commit `526e0c5`. Đi qua `rc-service` → `rc-ai` → `rc-core`, DB tạm, 3 bài tự soạn, kho khóa giả. Không gọi Claude hay API key, không đăng nhập/đăng xuất.

> **Cập nhật 29/12/2026:** lỗi chặn bên dưới đã sửa ở `fc6a914`. Lin chạy lại `codex_real --ignored` bằng Codex thật (codex-cli 0.180.0): 2/2 đạt, cả 3 bài tạo được câu hỏi. Phần dưới giữ nguyên làm hồ sơ trước khi sửa.

## Lỗi chặn: engine Codex trong app hỏng ở mọi bài (giao Lin, mức nghiêm trọng)

- **Kết quả mong đợi:** `GenerateQuiz` với Codex trả bộ nháp.
- **Kết quả thật:** 3/3 bài trả `Failed(Refused, retryable: false)` sau lời gọi đầu (22,5 / 30,9 / 35,7 giây).
- **Nguyên nhân gốc:** vì app tắt `code_mode_host`, Codex in trước `turn.started` một mục:
  `{"type":"item.completed","item":{"type":"error","message":"Code Mode is unavailable because code-mode host is disabled. …","severity":"warning"}}`.
  `codex_reply` (`crates/rc-ai/src/cli/mod.rs`) coi mọi mục khác `reasoning`/`agent_message` là từ chối. Câu trả lời đúng khuôn vẫn đến ngay sau đó.
- **Vì sao test CLI giả không bắt được:** CLI giả không in mục cảnh báo này.
- **Gợi ý sửa (chưa làm):** chỉ bỏ qua đúng mục `error` + `warning` có thông báo "Code Mode is unavailable"; mọi mục lạ khác vẫn từ chối. Thêm dòng này vào CLI giả. Không bật lại `code_mode_host`.
- **Tái hiện:** `cargo test -p rc-accept --test codex_real codex_generates -- --ignored --nocapture`

## Số đo chẩn đoán (KHÔNG phải hành vi hiện tại của app)

Chạy lại cùng 3 bài qua lớp bọc chỉ bỏ đúng dòng cảnh báo trên, để xem phần sau có chạy không.

| Bài (mức) | Qua lọc | Bị loại | Số lời gọi | Thời gian | Lỗi |
|---|---|---|---|---|---|
| Vườn rau sau trường (nhận biết, 204 từ) | 5 | 0 | 3 | 36,7 giây | không |
| Chiếc cầu tre (thông hiểu, 202 từ) | 5 | 1 `WordOverlap` | 6 | 63,8 giây | không |
| Vì sao lá đổi màu (vận dụng, 213 từ) | 4 | 2 `WordOverlap` | 4 | 64,7 giây | không |

13 lời gọi này chỉ có mục `error` (cảnh báo trên) và `agent_message`, không có mục gọi công cụ. Đọc qua 14 câu, đáp án đánh dấu khớp bài; **đây không phải chấm chất lượng**, vẫn cần giáo viên.

Lớp bọc (đặt `RC_CODEX_BIN` trỏ tới nó, `OUT` là tệp tạm):

```sh
#!/bin/sh
if [ "$1" = exec ]; then
  /opt/homebrew/bin/codex "$@" > "$OUT"; s=$?   # thay $OUT bằng đường dẫn thật: app xóa biến môi trường
  /usr/bin/grep -v '"type":"error","message":"Code Mode is unavailable' "$OUT"
  exit $s
fi
exec /opt/homebrew/bin/codex "$@"
```

## Hủy giữa chừng (không dùng lớp bọc): đạt

Hủy khi `codex exec` đã chạy 6 giây (vòng tạo đầu): sự kiện `Cancelled`, sạch tiến trình sau 0,13 giây, không còn tiến trình con. Lúc hủy chỉ thấy 1 tiến trình, nên việc diệt tiến trình cháu vẫn chỉ được CLI giả kiểm.

## Ghi thêm

- Gọi trực tiếp, `codex exec` in cảnh báo ra stderr rằng phiên "configured to ask a human for approval" và yêu cầu phê duyệt bị từ chối ngay. Không làm hỏng lượt nào. Lin cân nhắc ghi rõ `approval_policy="never"` (chưa thử).
- Chưa thử: hủy ở vòng kiểm, bài có số bị che, bài dài gần 1500 từ, mất mạng, hết lượt, giao diện thật.
- Lượt dùng đã tốn hôm nay: khoảng 19 lời gọi Codex (gồm 2 lần thử hủy).

## Chạy lại

```
cargo test -p rc-accept --test codex_real -- --ignored --nocapture --test-threads=1
```

Test `ignored` nên CI không gọi AI. Bài tạo câu hỏi **đang đỏ** cho tới khi lỗi trên được sửa.
