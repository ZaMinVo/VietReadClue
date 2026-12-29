//! PDFKit và Vision. Chạy trong luồng riêng của `import_file`.

use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_pdf_kit::PDFDocument;
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};
use rc_contract::ErrorKind;

/// Đủ rộng cho 1.500 từ; PDF dài hơn thì dừng đọc, bản nháp đã bị báo quá dài.
const PDF_BYTES_CAP: usize = 200_000;

#[allow(unsafe_code)]
pub(crate) fn pdf(bytes: &[u8]) -> Result<String, ErrorKind> {
    autoreleasepool(|_| {
        let data = NSData::with_bytes(bytes);
        // SAFETY: `data` còn sống suốt lời gọi; PDFKit trả `nil` khi không đọc được.
        let document = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) }
            .ok_or(ErrorKind::CorruptFile)?;
        // SAFETY: chỉ đọc thuộc tính của đối tượng vừa tạo, trong cùng một luồng.
        if unsafe { document.isLocked() } {
            return Err(ErrorKind::PdfLocked);
        }
        let mut text = String::new();
        // SAFETY: như trên; `pageAtIndex` chỉ nhận chỉ số nhỏ hơn `pageCount`.
        for index in 0..unsafe { document.pageCount() } {
            autoreleasepool(|_| {
                if let Some(page) = unsafe { document.pageAtIndex(index) }
                    && let Some(content) = unsafe { page.string() }
                {
                    text.push_str(&content.to_string());
                    text.push('\n');
                }
            });
            if text.len() > PDF_BYTES_CAP {
                break;
            }
        }
        Ok(text)
    })
}

pub(crate) fn image(bytes: &[u8]) -> Result<String, ErrorKind> {
    autoreleasepool(|_| {
        let data = NSData::with_bytes(bytes);
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str(
            "vi-VT",
        )]));
        request.setUsesLanguageCorrection(true);
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &NSDictionary::new(),
        );
        let base: &VNRequest = &request;
        handler
            .performRequests_error(&NSArray::from_slice(&[base]))
            .map_err(|_| ErrorKind::CorruptFile)?;
        Ok(request
            .results()
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(|line| line.topCandidates(1).firstObject())
                    .map(|candidate| candidate.string().to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default())
    })
}
