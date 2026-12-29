# Áp nhận diện VietReadClue (ZaMinVo yêu cầu 29/12/2026)

Nguồn: /Users/vogiaminh/Desktop/Projects/CASANOS/SSS_prod/VietReadClue/thuong-hieu/chot/ (huong-dan.html, mau.css, logo/, icon/).
Người làm: Pixel. Ada kiểm lại.

## Phạm vi
- Màu trong theme.rs: chính #37327f, nhấn #8fe3b0, nền #eeedf9, chữ #191640, chữ phụ #5b5875, đúng #1c6b45, sai #a3262f. Màu suy ra (viền, nền nhạt đúng/sai) cùng tông; màu cảnh báo giữ nguyên.
- Đoạn căn cứ: nền bạc hà, gạch chân chàm.
- Không đặt chữ bạc hà trên nền trắng. Đúng/sai luôn kèm chữ hoặc ký hiệu.
- Logo ngang ở đầu app (cao >= 24 px, không méo, không đổ bóng); icon cửa sổ từ icon/VietReadClue-1024.png.
- Tên hiển thị (tiêu đề cửa sổ, đầu trang, câu chữ) đổi thành VietReadClue.

## Không đổi
Thư mục dữ liệu "Application Support/ReadClue", tên khóa Keychain, đuôi .readclue, tên crate, nội dung bài.

## Nghiệm thu
Ảnh 01-08 chụp lại và mở xem, chữ không bị cắt; cặp màu chữ đạt tương phản 4,5:1; fmt, clippy --workspace -D warnings, cargo test --workspace exit 0.
