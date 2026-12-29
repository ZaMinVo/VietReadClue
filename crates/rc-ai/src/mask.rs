/// Che số điện thoại và số định danh dạng ASCII. Giữ nguyên độ dài byte và
/// dấu phân cách để vị trí căn cứ vẫn dùng được với văn bản gốc.
///
/// Xét mọi đoạn bắt đầu từ từng nhóm chữ số, rồi che hợp của các đoạn khớp, nên
/// một số đứng trước không làm sót đuôi số điện thoại đứng sau.
pub fn mask_passage(text: &str) -> (String, u32) {
    let mut masked = text.to_owned().into_bytes();
    let groups = digit_groups(text.as_bytes());
    let formatted = formatted_numbers(text, &groups);
    let mut count = 0u32;
    // Nhóm đầu tiên chưa thuộc số nào đã che.
    let mut covered = 0;
    for first in 0..groups.len() {
        if formatted[first] {
            continue;
        }
        let Some(last) = longest_match(text, &groups, &formatted, first) else {
            continue;
        };
        for byte in &mut masked[groups[first].0..groups[last].1] {
            if byte.is_ascii_digit() {
                *byte = b'X';
            }
        }
        if first >= covered {
            count = count.saturating_add(1);
        }
        covered = covered.max(last + 1);
    }
    (
        String::from_utf8(masked).expect("only ASCII digits were replaced"),
        count,
    )
}

/// Vị trí byte của từng dãy chữ số liền nhau.
fn digit_groups(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let length = bytes[start..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if length > 0 {
            groups.push((start, start + length));
        }
        start += length.max(1);
    }
    groups
}

/// Đánh dấu các nhóm thuộc một số viết theo hàng nghìn (`100.000.000`,
/// `1.000.000,50`): đó là tiền hoặc số lượng, không phải số điện thoại.
fn formatted_numbers(text: &str, groups: &[(usize, usize)]) -> Vec<bool> {
    let mark = |i: usize| match &text[groups[i - 1].1..groups[i].0] {
        "." => Some('.'),
        "," => Some(','),
        _ => None,
    };
    let length = |i: usize| groups[i].1 - groups[i].0;
    let mut formatted = vec![false; groups.len()];
    let mut first = 0;
    while first < groups.len() {
        let mut end = first + 1;
        while end < groups.len() && mark(end).is_some() {
            end += 1;
        }
        // Số 0 đứng đầu, dấu `+` hoặc mã nước 84 là dấu hiệu số điện thoại.
        let head = &text[groups[first].0..groups[first].1];
        let digits: usize = (first..end).map(length).sum();
        let phone = head.starts_with('0')
            || text[..groups[first].0].ends_with('+')
            || (head == "84" && (11..=12).contains(&digits));
        if end - first > 1 && length(first) <= 3 && !phone {
            let thousands = mark(first + 1);
            let mut whole = end;
            if mark(end - 1) != thousands && length(end - 1) <= 2 {
                whole -= 1;
            }
            if (first + 1..whole).all(|i| mark(i) == thousands && length(i) == 3) {
                formatted[first..end].fill(true);
            }
        }
        first = end;
    }
    formatted
}

/// Hai nhóm chữ số có thể thuộc cùng một số.
fn joins(text: &str, left: (usize, usize), right: (usize, usize)) -> bool {
    let gap = &text[left.1..right.0];
    let allowed = |c: char| {
        matches!(
            c,
            ' ' | '\t' | '.' | '(' | ')' | '/' | ',' | '-'
                // Khoảng trắng không ngắt, khoảng trắng hẹp, các loại gạch.
                | '\u{a0}' | '\u{2007}' | '\u{2009}' | '\u{202f}'
                | '\u{2010}'..='\u{2015}' | '\u{2212}'
        )
    };
    if gap.chars().count() > 4 || !gap.chars().all(allowed) {
        return false;
    }
    // `/` và `,` còn dùng cho ngày tháng, số thập phân, liệt kê: chỉ nối khi
    // viết liền và hai bên đều đủ dài.
    if gap.contains(['/', ',']) {
        return matches!(gap, "/" | ",") && left.1 - left.0 >= 3 && right.1 - right.0 >= 3;
    }
    true
}

/// Nhóm cuối của đoạn dài nhất bắt đầu ở `first` trông giống số điện thoại
/// hoặc số định danh.
fn longest_match(
    text: &str,
    groups: &[(usize, usize)],
    formatted: &[bool],
    first: usize,
) -> Option<usize> {
    let mut digits = 0;
    let mut prefix = [0; 3];
    let mut best = None;
    for i in first..groups.len() {
        if i > first && (formatted[i] || !joins(text, groups[i - 1], groups[i])) {
            break;
        }
        for &byte in &text.as_bytes()[groups[i].0..groups[i].1] {
            if let Some(slot) = prefix.get_mut(digits) {
                *slot = byte;
            }
            digits += 1;
        }
        if digits > 12 {
            break;
        }
        let domestic = prefix[0] == b'0' && (10..=11).contains(&digits);
        let international = prefix[..2] == *b"84" && (11..=12).contains(&digits);
        if domestic || international || digits == 12 || digits == 9 {
            best = Some(i);
        }
    }
    best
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

    #[test]
    fn mask_leaves_no_digits_of_a_phone_after_another_number() {
        for text in ["Phòng 12345. 0912 345 678", "Phòng 12345 0912 345 678"] {
            let (masked, _) = mask_passage(text);
            assert!(masked.ends_with("XXXX XXX XXX"), "{masked}");
        }
    }

    #[test]
    fn mask_hides_numbers_written_with_other_separators() {
        for text in [
            "0912/345/678",
            "0912,345,678",
            "0912–345–678",
            "0912—345—678",
            "0912\u{a0}345\u{a0}678",
            "0912\u{202f}345\u{2011}678",
            "+84.912.345.678",
            "001.204.012.345",
        ] {
            let (masked, count) = mask_passage(text);
            assert_eq!(count, 1, "{text:?} -> {masked:?}");
            assert_eq!(masked.len(), text.len());
            assert!(
                !masked.chars().any(|c| c.is_ascii_digit()) || text.starts_with('+'),
                "{masked}"
            );
            assert!(
                !masked.contains("678") && !masked.contains("345"),
                "{masked}"
            );
        }
    }

    #[test]
    fn mask_leaves_money_dates_and_lists() {
        for text in [
            "Giá 100.000.000 đồng.",
            "Giá 1.000.000,50 đồng, hay 123,456,789 USD.",
            "Từ 12/03/2026 - 15/04/2026.",
            "Các năm 1945, 1954, 1975.",
            "Số pi là 3,14159265.",
        ] {
            assert_eq!(mask_passage(text), (text.to_owned(), 0));
        }
    }
}
