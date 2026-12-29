//! Test theo Scenario của change `fix-phone-masking`
//! (`openspec/changes/fix-phone-masking/specs/outbound-number-masking/spec.md`).

use rc_ai::mask::mask_passage;

/// Che mọi chữ số, giữ nguyên phần còn lại.
fn hide(text: &str) -> String {
    text.replace(|c: char| c.is_ascii_digit(), "X")
}

/// So từng dòng `(bài, phần gửi, số lượng đã che)`; báo mọi dòng sai một lượt.
fn check(rows: impl IntoIterator<Item = (String, String, u32)>) {
    let mut total = 0;
    let mut wrong = Vec::new();
    for (text, sent, count) in rows {
        total += 1;
        let actual = mask_passage(&text);
        // Căn cứ dùng vị trí byte, nên độ dài không được đổi.
        if actual.0.len() != text.len() || actual != (sent.clone(), count) {
            wrong.push(format!(
                "{text:?}\n    chờ  {:?}\n    nhận {actual:?}",
                (sent, count)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "sai {}/{total} ví dụ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Mỗi mục là đúng một số điện thoại hoặc số định danh: thử đứng riêng và
/// nằm giữa câu.
fn masked<S: AsRef<str>>(numbers: impl IntoIterator<Item = S>) {
    check(numbers.into_iter().flat_map(|number| {
        let number = number.as_ref();
        [number.to_owned(), format!("Gọi {number} nhé.")].map(|text| {
            let sent = hide(&text);
            (text, sent, 1)
        })
    }));
}

fn kept(texts: &[&str]) {
    check(
        texts
            .iter()
            .map(|text| (text.to_string(), text.to_string(), 0)),
    );
}

// Requirement: Che số điện thoại viết với nhiều dấu ngăn

#[test]
fn slash_with_spaces_is_masked() {
    check([(
        "Gọi 0912 / 345 / 678 nhé".into(),
        "Gọi XXXX / XXX / XXX nhé".into(),
        1,
    )]);
}

#[test]
fn other_separators_are_masked() {
    masked([
        "0912, 345, 678",
        "0912 ,345 ,678",
        "0912;345;678",
        "0912:345:678",
        "0912|345|678",
        r"0912\345\678",
        "0912_345_678",
        "0912~345~678",
        "0912*345*678",
        "0912·345·678",
        "0912 • 345 • 678",
    ]);
}

/// Design: tối đa 2 khoảng trắng mỗi bên dấu ngăn mới.
#[test]
fn every_new_separator_is_masked_with_two_spaces_on_each_side() {
    masked(
        ["/", ",", ";", ":", "|", "\\", "_", "~", "*", "·", "•"]
            .map(|mark| format!("0912  {mark}  345  {mark}  678")),
    );
}

#[test]
fn mixed_separators_are_masked() {
    masked(["0912 / 345 678", "0912 , 345 / 678"]);
}

#[test]
fn landline_and_country_code_are_masked() {
    masked([
        "024 / 3825 / 1234",
        "+84 / 912 / 345 / 678",
        "+84 912 / 345 / 678",
    ]);
}

/// Design: di động có đầu số 3, 5, 7, 8, 9; mã nước có hoặc không có `+`.
#[test]
fn every_mobile_prefix_is_masked() {
    masked(["3", "5", "7", "8", "9"].into_iter().flat_map(|prefix| {
        [
            format!("0{prefix}12 / 345 / 678"),
            format!("84 / {prefix}12 / 345 / 678"),
        ]
    }));
}

#[test]
fn number_broken_across_lines_is_masked() {
    masked(["0912 345\n678", "0912 345\r\n678", "0912\n345\n678"]);
}

#[test]
fn unicode_spaces_and_hidden_characters_are_masked() {
    let new_spaces = ('\u{2000}'..='\u{200a}').filter(|c| !matches!(c, '\u{2007}' | '\u{2009}'));
    let hidden = [
        '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}', '\u{ad}',
    ];
    masked(
        new_spaces
            .chain(hidden)
            .map(|gap| format!("0912{gap}345{gap}678")),
    );
}

/// Design: ký tự ẩn coi như không có, kể cả khi nằm giữa một nhóm.
#[test]
fn hidden_character_inside_a_group_is_masked() {
    masked(["09\u{200b}12 345 678", "0912 3\u{ad}45 678"]);
}

#[test]
fn two_adjacent_numbers_are_both_masked() {
    check([(
        "0912 / 345 / 678 / 0987 / 654 / 321".into(),
        "XXXX / XXX / XXX / XXXX / XXX / XXX".into(),
        2,
    )]);
}

#[test]
fn phone_next_to_an_ordinary_number_is_masked_alone() {
    check([
        (
            "Năm 2026 / 0912 / 345 / 678".into(),
            "Năm 2026 / XXXX / XXX / XXX".into(),
            1,
        ),
        (
            "0912 / 345 / 678 / 2026".into(),
            "XXXX / XXX / XXX / 2026".into(),
            1,
        ),
    ]);
}

// Requirement: Không che thêm số thường

#[test]
fn dates_times_and_years_are_kept() {
    kept(&[
        "05 / 09 / 2026",
        "Từ 05 / 09 / 2026 đến 12 / 10 / 2026",
        "08:30:00",
        "08:30, 09:45, 10:15",
        "Các năm 1945, 1954, 1975.",
        "1945 / 1954 / 1975",
    ]);
}

#[test]
fn money_measures_and_scores_are_kept() {
    kept(&[
        "Giá 12.000 / 15.000 / 18.000 đồng",
        "0,375 / 0,125 / 0,5",
        "Tỉ số 3 / 4",
    ]);
}

/// Đuôi của số viết theo hàng nghìn không được ghép với số đứng sau thành số
/// điện thoại: `050.000` rồi `2021` không phải `0500002021`.
#[test]
fn thousands_before_another_number_are_kept() {
    kept(&[
        "2020\t1.050.000\n2021\t1.080.000\n2022\t1.120.000",
        "Dân số 1.050.000\n2026",
        "Giá 1.035.000; 1945",
        "12.090.000 | 2026",
        "84.500.000\n120.000",
    ]);
}

#[test]
fn number_lists_are_kept() {
    kept(&[
        "01, 02, 03, 04, 05",
        "001, 002, 003, 004",
        "100, 200, 300, 400",
        "100 / 200 / 300",
        "Phòng 101 / 102 / 103",
        "Lớp 6 / 7 / 8 / 9",
    ]);
}

#[test]
fn years_on_separate_lines_are_kept() {
    kept(&["1945\n1954\n1975", "1945\r\n1954\r\n1975"]);
}

/// Chỉ một lần xuống dòng mới nối số; dòng trống là sang đoạn khác.
#[test]
fn numbers_in_separate_paragraphs_are_kept() {
    kept(&["0912 345\n\n678", "0912 345\r\n\r\n678"]);
}

#[test]
fn incomplete_or_wrong_prefix_is_kept() {
    kept(&["0912 / 345", "0123 / 456 / 789", "912 / 345 / 678"]);
}

/// Mục "Không làm" của proposal, ZaMinVo duyệt 29/12/2026: giống ngày hoặc
/// danh sách nên không che.
#[test]
fn accepted_exceptions_are_kept() {
    kept(&["09 / 12 / 34 / 56 / 78", "001 / 204 / 012 / 345"]);
}

// Requirement: Giữ kết quả che hiện có và vị trí căn cứ

#[test]
fn numbers_already_masked_stay_masked() {
    masked([
        "0912 345 678",
        "0912/345/678",
        "(0912) 345 678",
        "+84 (0) 912 345 678",
        "0084 912 345 678",
        "001204012345",
        "0912\u{2007}345\u{2007}678",
        "0912\u{2009}345\u{2009}678",
    ]);
}

#[test]
fn text_without_numbers_is_unchanged() {
    kept(&["", "Bà Tư kể / chuyện; cũ:\nở quê\u{200b} nhà • xưa."]);
}
