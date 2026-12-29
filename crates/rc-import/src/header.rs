//! Nhận loại file và loại file cụt trước khi đưa cho thư viện của macOS,
//! vì thư viện có thể tự vá file cụt và trả về một phần nội dung.

use rc_contract::ErrorKind;

pub(crate) enum Format {
    Pdf,
    Image { pixels: u64 },
}

pub(crate) fn inspect(bytes: &[u8]) -> Result<Format, ErrorKind> {
    if bytes.starts_with(b"%PDF-") {
        let tail = &bytes[bytes.len().saturating_sub(4096)..];
        tail.windows(5)
            .any(|window| window == b"%%EOF")
            .then_some(Format::Pdf)
            .ok_or(ErrorKind::CorruptFile)
    } else if let Some(chunks) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        png(chunks).ok_or(ErrorKind::CorruptFile)
    } else if let Some(segments) = bytes.strip_prefix(b"\xff\xd8") {
        jpeg(segments).ok_or(ErrorKind::CorruptFile)
    } else {
        Err(ErrorKind::UnsupportedFile)
    }
}

fn be32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?))
}

/// Đi hết các khối tới `IEND`; khối đầu phải là `IHDR`.
fn png(mut rest: &[u8]) -> Option<Format> {
    let mut pixels = None;
    loop {
        let length = usize::try_from(be32(rest)?).ok()?;
        let kind = rest.get(4..8)?;
        let next = rest.get(length.checked_add(12)?..)?;
        if pixels.is_none() {
            if kind != b"IHDR" {
                return None;
            }
            let width = u64::from(be32(rest.get(8..)?)?);
            let height = u64::from(be32(rest.get(12..)?)?);
            pixels = Some(width * height);
        }
        if kind == b"IEND" {
            return pixels.map(|pixels| Format::Image { pixels });
        }
        rest = next;
    }
}

/// Đi các đoạn tới dữ liệu ảnh, lấy kích thước ở đoạn SOF, rồi đòi dấu kết thúc.
fn jpeg(mut rest: &[u8]) -> Option<Format> {
    let mut pixels = None;
    loop {
        let [0xff, marker, tail @ ..] = rest else {
            return None;
        };
        if *marker == 0xff {
            rest = &rest[1..];
            continue;
        }
        let length = usize::from(u16::from_be_bytes(tail.get(..2)?.try_into().ok()?));
        let body = tail.get(2..length)?;
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let height = u16::from_be_bytes(body.get(1..3)?.try_into().ok()?);
            let width = u16::from_be_bytes(body.get(3..5)?.try_into().ok()?);
            pixels = Some(u64::from(width) * u64::from(height));
        }
        rest = tail.get(length..)?;
        if *marker == 0xda {
            return rest
                .windows(2)
                .any(|window| window == [0xff, 0xd9])
                .then_some(Format::Image { pixels: pixels? });
        }
    }
}
