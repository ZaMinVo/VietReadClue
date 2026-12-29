//! Bước thử B4: chạy đúng hai thư viện mà rc-import sẽ dùng (Vision, PDFKit).
//! Dùng: ocr-spike <thư mục> → in JSON {tên tệp: chữ lấy được}.

use std::{collections::BTreeMap, fs, time::Instant};

use objc2::{AnyThread, rc::autoreleasepool};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_pdf_kit::PDFDocument;
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

fn ocr(bytes: &[u8]) -> String {
    let data = NSData::with_bytes(bytes);
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str("vi-VT")]));
    request.setUsesLanguageCorrection(true);
    let handler = unsafe {
        VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &NSDictionary::new(),
        )
    };
    let base: &VNRequest = &request;
    handler
        .performRequests_error(&NSArray::from_slice(&[base]))
        .expect("Vision");
    let results = request.results().expect("kết quả");
    results
        .iter()
        .filter_map(|line| line.topCandidates(1).firstObject())
        .map(|text| text.string().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn pdf(bytes: &[u8]) -> String {
    let data = NSData::with_bytes(bytes);
    let document = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) }.expect("PDF");
    (0..unsafe { document.pageCount() })
        .filter_map(|i| unsafe { document.pageAtIndex(i)?.string() })
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() {
    let folder = std::env::args().nth(1).expect("thư mục");
    let mut out = BTreeMap::new();
    let mut slowest = 0.0f64;
    for entry in fs::read_dir(folder).expect("đọc thư mục") {
        let path = entry.expect("mục").path();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !["jpg", "pdf"].contains(&extension) {
            continue;
        }
        let bytes = fs::read(&path).expect("đọc tệp");
        let started = Instant::now();
        let text = autoreleasepool(|_| {
            if extension == "pdf" {
                pdf(&bytes)
            } else {
                ocr(&bytes)
            }
        });
        slowest = slowest.max(started.elapsed().as_secs_f64());
        out.insert(path.file_name().unwrap().to_string_lossy().into_owned(), text);
    }
    eprintln!("{} tệp, chậm nhất {slowest:.2} giây", out.len());
    println!("{}", serde_json::to_string_pretty(&out).expect("JSON"));
}
