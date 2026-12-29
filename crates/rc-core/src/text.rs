//! Chuẩn hóa chữ tiếng Việt và tách đoạn.

use rc_contract::Span;
use unicode_normalization::UnicodeNormalization;

pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// Đoạn là một dòng có chữ. `rc-ai` phải đánh số đoạn gửi cho mô hình đúng theo hàm này.
/// Đoạn đầu là số 0; vị trí là byte trong `text`, đã bỏ khoảng trắng hai đầu.
pub fn paragraphs(text: &str) -> Vec<Span> {
    let mut offset = 0;
    text.split_inclusive('\n')
        .filter_map(|line| {
            let trimmed = line.trim();
            let start = offset + line.len() - line.trim_start().len();
            offset += line.len();
            if trimmed.is_empty() {
                return None;
            }
            Some(Span {
                start: u32::try_from(start).ok()?,
                end: u32::try_from(start + trimmed.len()).ok()?,
            })
        })
        .collect()
}

/// Chữ thường, NFC, tách theo mọi ký tự không phải chữ hay số.
pub(crate) fn words(s: &str) -> Vec<String> {
    nfc(&s.to_lowercase())
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfc_composes_vietnamese() {
        assert_eq!(nfc("Tie\u{302}\u{301}ng"), "Ti\u{1ebf}ng");
    }

    #[test]
    fn paragraphs_skip_blank_lines_and_keep_byte_offsets() {
        let text = "  Bà Tư.\r\n\n \nRa chợ.\n";
        let got: Vec<&str> = paragraphs(text)
            .iter()
            .map(|s| &text[s.start as usize..s.end as usize])
            .collect();
        assert_eq!(got, ["Bà Tư.", "Ra chợ."]);
    }

    #[test]
    fn words_ignore_case_punctuation_and_composition() {
        assert_eq!(words("Chợ, «CHO\u{31b}\u{323}»!"), ["chợ", "chợ"]);
    }
}
