/// Che số điện thoại và số định danh dạng ASCII. Giữ nguyên độ dài byte và
/// dấu phân cách để vị trí căn cứ vẫn dùng được với văn bản gốc.
///
/// Xét mọi đoạn bắt đầu từ từng nhóm chữ số, rồi che hợp của các đoạn khớp, nên
/// một số đứng trước không làm sót đuôi số điện thoại đứng sau.
pub fn mask_passage(text: &str) -> (String, u32) {
    let mut numbers = find_numbers(text);
    // Ký tự ẩn coi như không có. Vẫn giữ kết quả trên bài gốc, để chữ số đứng
    // ngay sau ký tự ẩn không làm sót số đang được che.
    if text.contains(is_hidden) {
        let (visible, origin) = without_hidden(text);
        numbers.extend(
            find_numbers(&visible)
                .into_iter()
                .map(|(start, end)| (origin[start], origin[end - 1] + 1)),
        );
    }
    numbers.sort_unstable();

    let mut masked = text.to_owned().into_bytes();
    let mut count = 0u32;
    // Vị trí đầu tiên chưa thuộc số nào đã che.
    let mut covered = 0;
    for (start, end) in numbers {
        for byte in &mut masked[start..end] {
            if byte.is_ascii_digit() {
                *byte = b'X';
            }
        }
        if start >= covered {
            count = count.saturating_add(1);
        }
        covered = covered.max(end);
    }
    (
        String::from_utf8(masked).expect("only ASCII digits were replaced"),
        count,
    )
}

/// Vị trí byte của mọi đoạn cần che; các đoạn có thể chồng nhau.
fn find_numbers(text: &str) -> Vec<(usize, usize)> {
    let groups = digit_groups(text.as_bytes());
    let formatted = formatted_numbers(text, &groups);
    let mut numbers = Vec::new();
    for first in 0..groups.len() {
        // Không số nào bắt đầu ở giữa hay ở đầu một số viết theo hàng nghìn.
        // Đoạn bắt đầu trước đó vẫn được đi qua, như `0912 / 345.678`.
        if formatted[first] {
            continue;
        }
        let general = longest_match(text, &groups, &formatted, first);
        // `None` nhỏ hơn mọi `Some`, nên đây là đoạn dài hơn trong hai luật.
        if let Some(last) = general.max(separated_phone(text, &groups, first)) {
            numbers.push((groups[first].0, groups[last].1));
        }
    }
    numbers
}

/// Ký tự không hiện ra, hay lẫn trong chữ lấy từ PDF hoặc trang web.
fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{ad}'
    )
}

/// Bài không có ký tự ẩn, kèm vị trí trong bài gốc của từng byte còn lại.
fn without_hidden(text: &str) -> (String, Vec<usize>) {
    let mut visible = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices().filter(|&(_, c)| !is_hidden(c)) {
        visible.push(c);
        origin.extend(at..at + c.len_utf8());
    }
    (visible, origin)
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

/// Khoảng trắng trong một dòng, kể cả loại không ngắt và các loại rộng hẹp.
fn is_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}'
    )
}

/// Hai nhóm chữ số có thể thuộc cùng một số.
fn joins(text: &str, left: (usize, usize), right: (usize, usize)) -> bool {
    let gap = &text[left.1..right.0];
    let allowed = |c: char| {
        is_space(c)
            || matches!(
                c,
                '.' | '(' | ')' | '/' | ',' | '-' | '\u{2010}'..='\u{2015}' | '\u{2212}'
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

/// Chỗ ngăn là một dấu hay dùng để liệt kê, hoặc một lần xuống dòng, với tối
/// đa 2 khoảng trắng mỗi bên.
fn is_list_separator(gap: &str) -> bool {
    let mark = gap.trim_matches(is_space);
    let before = gap.len() - gap.trim_start_matches(is_space).len();
    let after = gap.trim_end_matches(is_space).len();
    matches!(
        mark,
        "/" | "," | ";" | ":" | "|" | "\\" | "_" | "~" | "*" | "·" | "•" | "\n" | "\r\n"
    ) && gap[..before].chars().count() <= 2
        && gap[after..].chars().count() <= 2
}

/// Nhóm cuối của số điện thoại bắt đầu ở `first` và có ít nhất một dấu liệt kê.
///
/// Các dấu này cũng ngăn ngày, năm và danh sách, nên chỉ nhận khi hai nhóm bên
/// dấu đủ dài và cả đoạn đúng dạng số điện thoại Việt Nam.
fn separated_phone(text: &str, groups: &[(usize, usize)], first: usize) -> Option<usize> {
    let group = |i: usize| &text[groups[i].0..groups[i].1];
    let mut digits = group(first).to_owned();
    let mut separated = false;
    for i in first + 1..groups.len() {
        if is_list_separator(&text[groups[i - 1].1..groups[i].0]) {
            let country_code = i - 1 == first && group(first) == "84";
            if (group(i - 1).len() < 3 && !country_code) || group(i).len() < 3 {
                return None;
            }
            separated = true;
        } else if !joins(text, groups[i - 1], groups[i]) {
            return None;
        }
        digits.push_str(group(i));
        if digits.len() > 12 {
            return None;
        }
        if separated && is_vietnamese_phone(&digits) {
            return Some(i);
        }
    }
    None
}

/// Di động 10 chữ số hoặc cố định 11 chữ số, bắt đầu bằng `0` hoặc mã nước 84.
fn is_vietnamese_phone(digits: &str) -> bool {
    let Some(rest) = digits
        .strip_prefix("84")
        .or_else(|| digits.strip_prefix('0'))
    else {
        return false;
    };
    match rest.as_bytes()[..] {
        [b'3' | b'5' | b'7' | b'8' | b'9', ..] => rest.len() == 9,
        [b'2', ..] => rest.len() == 10,
        _ => false,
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

    #[test]
    fn mask_keeps_hiding_a_phone_when_digits_follow_a_hidden_character() {
        for (text, sent) in [
            ("0912345678\u{200b}2026", "XXXXXXXXXX\u{200b}2026"),
            (
                "0912 / 345 / 678\u{200b}2026",
                "XXXX / XXX / XXX\u{200b}2026",
            ),
        ] {
            assert_eq!(mask_passage(text), (sent.to_owned(), 1));
        }
    }

    #[test]
    fn mask_hides_a_phone_whose_tail_looks_like_thousands() {
        for (text, sent) in [
            ("0912 / 345.678", "XXXX / XXX.XXX"),
            ("0912, 345.678", "XXXX, XXX.XXX"),
            ("0912\n345.678", "XXXX\nXXX.XXX"),
        ] {
            assert_eq!(mask_passage(text), (sent.to_owned(), 1));
        }
    }

    #[test]
    fn mask_leaves_groups_too_far_apart() {
        for text in ["0912   / 345 / 678", "0912 / / 345 / 678"] {
            assert_eq!(mask_passage(text), (text.to_owned(), 0));
        }
    }
}
