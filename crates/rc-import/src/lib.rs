//! Nhập chữ, PDF, ảnh. Crate duy nhất được dùng `unsafe`, phải mở từng chỗ.
//!
//! Mọi việc đọc file diễn ra trên máy. File là dữ liệu không tin cậy (T9): giới hạn cỡ,
//! số điểm ảnh và thời gian; loại file do nội dung quyết định, không theo đuôi tên.

mod garbled;
mod header;
#[cfg(target_os = "macos")]
mod mac;
mod reflow;

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use rc_contract::{Draft, DraftWarning, ErrorKind, SourceKind};
use unicode_normalization::UnicodeNormalization;

pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const MIN_WORDS: u32 = 150;
pub const MAX_WORDS: u32 = 1500;

/// Ảnh 10 MB vẫn có thể giải nén ra hàng tỉ điểm ảnh.
const MAX_PIXELS: u64 = 100_000_000;
const TIME_LIMIT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    Rejected(ErrorKind),
}

/// Bản nháp từ chữ đã có: chuẩn hóa NFC, đếm từ theo khoảng trắng, gắn cảnh báo.
pub fn draft_from_text(title: String, text: &str, source: SourceKind) -> Draft {
    let text: String = text.nfc().collect();
    let words = u32::try_from(text.split_whitespace().count()).unwrap_or(u32::MAX);
    let mut warnings = Vec::new();
    if source == SourceKind::Image {
        warnings.push(DraftWarning::OcrNeedsCheck);
    }
    if garbled::looks_garbled(&text) {
        warnings.push(DraftWarning::LooksGarbled);
    }
    if words < MIN_WORDS {
        warnings.push(DraftWarning::TooShort { min: MIN_WORDS });
    } else if words > MAX_WORDS {
        warnings.push(DraftWarning::TooLong { max: MAX_WORDS });
    }
    Draft {
        title,
        text,
        words,
        source,
        warnings,
    }
}

/// Đọc PDF, PNG hoặc JPEG thành bản nháp. Không ghi gì.
///
/// `cancelled` được hỏi mỗi 50 ms; khi trả `true` hàm trả về ngay. Thư viện của macOS
/// không dừng giữa chừng được, nên luồng đọc chạy nốt rồi kết quả bị bỏ.
pub fn import_file(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Draft, Failure> {
    if cancelled() {
        return Err(Failure::Cancelled);
    }
    let bytes = read(path).map_err(Failure::Rejected)?;
    let title = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().nfc().collect())
        .unwrap_or_default();

    let (send, receive) = mpsc::channel();
    thread::Builder::new()
        .name("rc-import".into())
        .spawn(move || {
            let _ = send.send(extract(&bytes));
        })
        .map_err(|_| Failure::Rejected(ErrorKind::CorruptFile))?;

    let deadline = Instant::now() + TIME_LIMIT;
    loop {
        let result = receive.recv_timeout(POLL);
        if cancelled() {
            return Err(Failure::Cancelled);
        }
        match result {
            Ok(Ok((source, text))) => return Ok(draft_from_text(title, &text, source)),
            Ok(Err(kind)) => return Err(Failure::Rejected(kind)),
            // Luồng đọc sập: coi như file hỏng.
            Err(RecvTimeoutError::Disconnected) => {
                return Err(Failure::Rejected(ErrorKind::CorruptFile));
            }
            Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                return Err(Failure::Rejected(ErrorKind::TimedOut));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Kiểm cỡ trước khi đọc. Chỉ mở file thường, vì mở FIFO sẽ treo.
fn read(path: &Path) -> Result<Vec<u8>, ErrorKind> {
    let too_large = ErrorKind::FileTooLarge {
        max_bytes: MAX_FILE_BYTES,
    };
    let metadata = fs::metadata(path).map_err(|_| ErrorKind::CorruptFile)?;
    if !metadata.is_file() {
        return Err(ErrorKind::UnsupportedFile);
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(too_large);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorKind::CorruptFile)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(too_large);
    }
    Ok(bytes)
}

fn extract(bytes: &[u8]) -> Result<(SourceKind, String), ErrorKind> {
    let (source, raw) = match header::inspect(bytes)? {
        header::Format::Pdf => (SourceKind::Pdf, pdf(bytes)?),
        header::Format::Image { pixels } if pixels > MAX_PIXELS => {
            return Err(ErrorKind::UnsupportedFile);
        }
        header::Format::Image { .. } => (SourceKind::Image, image(bytes)?),
    };
    let text = reflow::reflow(&raw);
    if text.is_empty() {
        return Err(match source {
            SourceKind::Pdf => ErrorKind::PdfHasNoText,
            _ => ErrorKind::NoTextFound,
        });
    }
    Ok((source, text))
}

#[cfg(target_os = "macos")]
use mac::{image, pdf};

#[cfg(not(target_os = "macos"))]
fn pdf(_: &[u8]) -> Result<String, ErrorKind> {
    Err(ErrorKind::NotInThisBuild)
}

#[cfg(not(target_os = "macos"))]
fn image(_: &[u8]) -> Result<String, ErrorKind> {
    Err(ErrorKind::NotInThisBuild)
}
