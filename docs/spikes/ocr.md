# Bước thử B4: OCR ảnh và lấy chữ PDF (task 1.4)

Đo ngày 29/12/2026 trên Mac M4 16 GB, macOS 15.6.1. Mã bỏ đi: `spikes/ocr/`.

## Kết luận

| Loại | Số tệp | Ký tự đúng (ngưỡng 98%) | Thấp nhất | Kết luận |
|---|---|---|---|---|
| Ảnh (Vision, `vi-VT`, chế độ chính xác) | 20 | 99,85% | 99,20% | **Đạt trên bộ giả lập** |
| PDF có lớp chữ (PDFKit) | 10 | 100,00% | 100,00% | **Đạt trên bộ tự tạo** |

Đọc mỗi tệp chậm nhất 1,25 giây qua hai lần đo.

**Giới hạn lớn:** không có ảnh chụp sách thật. Ảnh được vẽ bằng máy rồi làm nghiêng, đổ bóng, méo, mờ, thêm nhiễu. Không có trang cong, chữ in lem, chữ mặt sau thấm qua, chữ viết tay, hình minh họa hay bố cục sách giáo khoa. Số trên là cận trên, chưa phải độ chính xác với ảnh phụ huynh hoặc giáo viên chụp. App vẫn phải bắt người dùng kiểm lại chữ (`OcrNeedsCheck`).

## Lần đo đầu bị hỏng

Lần đầu ảnh chỉ đạt 97,10%. Bốn ảnh (05, 10, 15, 20) dùng phông Trebuchet MS, phông này trên macOS thiếu chữ có dấu nên ảnh toàn ô vuông: lỗi của dữ liệu thử, không phải của OCR. Đã đổi sang Tahoma, giữ nguyên điều kiện làm mờ và hạt giống, và cho script dừng khi phông thiếu chữ. Số lần đầu: `spikes/ocr/score-images-lan1.txt`.

## Cách đo

- Chữ gốc: 10 đoạn tự viết trong `corpus/passages.json`. Không dùng dữ liệu thật.
- Ảnh: 4 nhóm, mỗi nhóm 5: sạch; nghiêng 1–3,5° và đổ bóng; thêm mờ, nhiễu, JPEG; thêm méo phối cảnh và thu còn 55%.
- PDF: 10 phông, căn đều hoặc trái, 2 bản hai cột, 2 bản dài.
- Điểm: `1 - khoảng cách sửa / số ký tự gốc`, sau khi chuẩn hóa NFC và gộp khoảng trắng. Cách này không chấm việc giữ đúng ngắt đoạn.

## Chạy lại

```
cd spikes/ocr
mkdir -p data && python3 make_images.py data && swift make_pdfs.swift data
cargo build --release && ./target/release/ocr-spike data > results.json
python3 score.py data/truth-images.json results.json > score-images.txt
python3 score.py data/truth-pdfs.json results.json > score-pdfs.txt
```

Cần Pillow (đã dùng 11.3.0). Kết quả từng tệp: `score-images.txt`, `score-pdfs.txt`.
