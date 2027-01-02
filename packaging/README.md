# Đóng gói thử (chưa ký)

Bản này **chưa ký và công chứng**, chỉ để thử nội bộ. Ký và công chứng cần tài khoản Apple Developer (task 7.2).

## Dựng

```
packaging/build-app.sh
```

Kết quả ở `target/package/`: app, tệp `.zip` và mã kiểm `.sha256`. App chỉ chạy trên cùng loại chip với máy dựng.

File chạy chỉ có chữ ký ad-hoc do trình liên kết tự gắn, nên `codesign --verify VietReadClue.app` báo lỗi. Đã mở thử
bằng cách chạy thẳng file trong `Contents/MacOS/` trên máy dựng. Chưa thử mở từ Finder, chưa thử trên máy khác; bản
tải qua mạng có thể bị macOS báo là hỏng.

## Kiểm mã và cài

Trong thư mục chứa hai tệp:

```
shasum -a 256 -c VietReadClue-*-unsigned.zip.sha256
```

Giải nén rồi kéo `VietReadClue.app` vào Applications. Gatekeeper sẽ chặn app chưa ký; không khuyên người khác
bỏ chặn, chỉ dùng trên máy tự dựng.

## Quay lui

1. Thoát app.
2. Sao lưu `~/Library/Application Support/ReadClue/`.
3. Thay app bằng bản cũ đã lưu kèm mã kiểm.

Chưa kiểm bản cũ có mở được cơ sở dữ liệu do bản mới ghi hay không. Giữ bản sao lưu trước khi nâng cấp.
