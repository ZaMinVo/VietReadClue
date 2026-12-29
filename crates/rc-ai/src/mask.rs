/// Che số điện thoại và số định danh dạng ASCII. Giữ nguyên độ dài byte và
/// dấu phân cách để vị trí căn cứ vẫn dùng được với văn bản gốc.
pub fn mask_passage(text: &str) -> (String, u32) {
    let mut masked = text.to_owned().into_bytes();
    let bytes = text.as_bytes();
    let mut count = 0u32;
    let mut start = 0;
    while start < bytes.len() {
        if !bytes[start].is_ascii_digit() {
            start += 1;
            continue;
        }
        let end = number_end(bytes, start);
        if let Some(end) = end {
            for byte in &mut masked[start..end] {
                if byte.is_ascii_digit() {
                    *byte = b'X';
                }
            }
            count = count.saturating_add(1);
            start = end;
        } else {
            start += bytes[start..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
        }
    }
    (
        String::from_utf8(masked).expect("only ASCII digits were replaced"),
        count,
    )
}

fn number_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut end = start;
    let mut digits = 0;
    let mut best = None;
    let mut prefix = [0; 3];
    loop {
        while let Some(&byte) = bytes.get(end).filter(|b| b.is_ascii_digit()) {
            if let Some(slot) = prefix.get_mut(digits) {
                *slot = byte;
            }
            digits += 1;
            end += 1;
            if digits > 12 {
                return best;
            }
        }
        let domestic = prefix[0] == b'0' && (10..=11).contains(&digits);
        let international = prefix[..2] == *b"84" && (11..=12).contains(&digits);
        if domestic || international || digits == 12 || digits == 9 {
            best = Some(end);
        }
        // Stop at paragraph boundaries, punctuation outside a number, or text.
        let separator = bytes[end..]
            .iter()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'-' | b'.' | b'(' | b')'))
            .count();
        if separator == 0
            || separator > 4
            || !bytes.get(end + separator).is_some_and(u8::is_ascii_digit)
        {
            return best;
        }
        end += separator;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_hides_phone_and_id_numbers_and_keeps_byte_offsets() {
        let text = "Gọi 0912 345 678 hoặc +84 912-345-678; số 001204012345.";
        let (masked, count) = mask_passage(text);
        assert_eq!(count, 3);
        assert_eq!(masked.len(), text.len());
        assert_eq!(
            masked,
            "Gọi XXXX XXX XXX hoặc +XX XXX-XXX-XXX; số XXXXXXXXXXXX."
        );
    }

    #[test]
    fn mask_leaves_ordinary_numbers() {
        let text = "Năm 1945 có 12.000 người, 3 lớp, giá 250000 đồng.";
        assert_eq!(mask_passage(text), (text.to_owned(), 0));
    }
}
