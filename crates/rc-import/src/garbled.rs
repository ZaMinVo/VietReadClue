//! Dấu hiệu chữ sai bảng mã (TCVN3, VNI, UTF-8 đọc nhầm): giữa một từ xuất hiện ký tự
//! mà chữ Việt không dùng.

/// Chữ Latin-1 có trong tiếng Việt.
const VIETNAMESE_LATIN1: &str = "àáâãèéêìíòóôõùúýÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝ";
/// Ký hiệu TCVN3 dùng thay chữ có dấu. Không gồm ² ³ (đơn vị đo) và « » (dấu ngoặc).
const SYMBOLS: &str = "¡¢£¤¥¦§¨©ª¬\u{ad}®¯°±´µ¶·¸¹º¼½¾¿×÷‘’‚“”„†‡‰‹›ƒˆ˜™€\u{fffd}";

fn odd_letter(ch: char) -> bool {
    matches!(ch, '\u{c0}'..='\u{ff}') && ch.is_alphabetic() && !VIETNAMESE_LATIN1.contains(ch)
}

/// Một từ đáng ngờ nếu có chữ Latin-1 lạ, hoặc ký hiệu kẹp giữa hai chữ cái.
fn suspicious(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars.iter().any(|&ch| odd_letter(ch))
        || chars.windows(3).any(|three| {
            three[0].is_alphabetic()
                && SYMBOLS.contains(three[1])
                && !matches!(three[1], '‘' | '’')
                && three[2].is_alphabetic()
        })
}

/// Từ 3 từ đáng ngờ và chiếm từ 5% trở lên; tên riêng nước ngoài lẻ tẻ không tính.
pub(crate) fn looks_garbled(text: &str) -> bool {
    let (mut words, mut odd) = (0usize, 0usize);
    for word in text.split_whitespace() {
        words += 1;
        odd += usize::from(suspicious(word));
    }
    odd >= 3 && odd * 20 >= words
}
