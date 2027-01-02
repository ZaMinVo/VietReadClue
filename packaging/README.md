# Đóng gói thử (chưa ký)

Bản này **chưa ký và công chứng**, chỉ để thử nội bộ. Ký và công chứng cần tài khoản Apple Developer (task 7.2).

## Dựng

```
packaging/build-app.sh
```

Kết quả ở `target/package/`: app, tệp `.zip` và mã kiểm `.sha256`. App chỉ chạy trên cùng loại chip với máy dựng.

Giấy phép các phông nhúng nằm trong `VietReadClue.app/Contents/Resources/`; `FONTS.txt` ở đó ghi phông nào theo
giấy phép nào.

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

## Sao lưu trước khi nâng cấp

App không tự sao lưu. Trước khi thay bằng bản mới, thoát app rồi chép cả thư mục dữ liệu, và giữ bản app đang
dùng (tệp `.zip` kèm mã kiểm):

```
ditto "$HOME/Library/Application Support/ReadClue" "$HOME/ReadClue-sao-luu-$(date +%Y%m%d-%H%M%S)"
```

Khóa API nằm trong Keychain, không nằm trong bản sao này.

## Quay lui

Chưa có bản sao lưu tạo trước khi nâng cấp thì **dừng ở đây, không làm bước 2**: app sẽ mở ra trống.

1. Thoát app.
2. Cất dữ liệu hiện tại sang chỗ khác (đổi tên, không xóa):

   ```
   mv "$HOME/Library/Application Support/ReadClue" "$HOME/ReadClue-sau-nang-cap-$(date +%Y%m%d-%H%M%S)"
   ```

3. Khôi phục bản sao lưu tạo trước khi nâng cấp (thay `<ngày-giờ>` bằng tên thư mục đã tạo):

   ```
   ditto "$HOME/ReadClue-sao-luu-<ngày-giờ>" "$HOME/Library/Application Support/ReadClue"
   ```

4. Kiểm mã bản cũ, rồi thay app bằng bản đó.

Dữ liệu ghi sau lần sao lưu không có trong bản khôi phục; nó còn trong thư mục đã cất ở bước 2. Chưa thử quay lui
giữa hai phiên bản app. Bản app cũ báo lỗi và không ghi nếu `user_version` của cơ sở dữ liệu cao hơn mức nó biết.
