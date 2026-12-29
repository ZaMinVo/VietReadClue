//! PDF và OCR xuống dòng theo khổ giấy, trong khi phần còn lại của app coi mỗi dòng là
//! một đoạn. Nối các dòng lại; chỉ giữ ngắt đoạn khi có dấu hiệu rõ.

/// Ngắt đoạn khi: có dòng trống; dòng sau là lời thoại; hoặc dòng trước ngắn hơn 3/4
/// dòng dài nhất và đã kết câu, hay dòng sau mở đầu bằng chữ hoa.
pub(crate) fn reflow(raw: &str) -> String {
    let longest = raw
        .lines()
        .map(|line| line.trim().chars().count())
        .max()
        .unwrap_or(0);
    let mut text = String::new();
    let mut previous = "";
    for line in raw.lines().map(str::trim) {
        if line.is_empty() {
            previous = "";
            continue;
        }
        if !text.is_empty() {
            let short = previous.chars().count() * 4 < longest * 3;
            let ended = previous.ends_with(['.', '!', '?', '…', ':', '"', '”', '»']);
            let capital = line.chars().next().is_some_and(char::is_uppercase);
            let speech = line.starts_with(['-', '–', '—']);
            let broken = previous.is_empty() || speech || (short && (ended || capital));
            text.push(if broken { '\n' } else { ' ' });
        }
        text.push_str(line);
        previous = line;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::reflow;

    #[test]
    fn wrapped_lines_join_and_real_breaks_stay() {
        let raw = "Con đường làng\nBà Tư dậy từ sớm để ra chợ mua rau cho cả nhà. Trời\n\
                   còn mờ sương.\nTrưa, bà nấu canh chua và kho một nồi cá thật ngon.\n\
                   - Mẹ về rồi!\n\n  Cả nhà ăn cơm.  ";
        assert_eq!(
            reflow(raw),
            "Con đường làng\nBà Tư dậy từ sớm để ra chợ mua rau cho cả nhà. Trời còn mờ sương.\n\
             Trưa, bà nấu canh chua và kho một nồi cá thật ngon.\n- Mẹ về rồi!\nCả nhà ăn cơm."
        );
        assert_eq!(reflow(" \n\n"), "");
    }
}
