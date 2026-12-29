//! Kịch bản của specs/document-import.
#![cfg(target_os = "macos")]

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rc_contract::{Draft, DraftWarning, ErrorKind, SourceKind};
use rc_import::{Failure, MAX_FILE_BYTES, draft_from_text, import_file};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn import(path: &Path) -> Result<Draft, Failure> {
    import_file(path, &|| false)
}

fn rejected(path: &Path) -> ErrorKind {
    match import(path) {
        Err(Failure::Rejected(kind)) => kind,
        other => panic!("phải bị từ chối, được {other:?}"),
    }
}

fn temp(name: &str, bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    (dir, path)
}

#[test]
fn photo_of_a_page_becomes_a_draft_that_asks_for_checking() {
    for name in ["trang.png", "trang.jpg"] {
        let draft = import(&fixture(name)).unwrap();
        assert_eq!(draft.source, SourceKind::Image);
        assert_eq!(draft.title, "trang");
        assert!(draft.text.contains("Bà Tư dậy từ sớm"), "{}", draft.text);
        assert!(draft.text.contains("canh chua"), "{}", draft.text);
        assert!(draft.warnings.contains(&DraftWarning::OcrNeedsCheck));
        assert!(!draft.warnings.contains(&DraftWarning::LooksGarbled));
    }
}

#[test]
fn pdf_with_a_text_layer_becomes_a_draft() {
    let draft = import(&fixture("chu.pdf")).unwrap();
    assert_eq!(draft.source, SourceKind::Pdf);
    assert!(
        draft.text.starts_with("Bà Tư dậy từ sớm để ra chợ."),
        "{}",
        draft.text
    );
    // Dòng bị ngắt do khổ giấy phải được nối lại thành một đoạn.
    assert!(!draft.text.contains('\n'), "{}", draft.text);
    assert_eq!(draft.words, draft.text.split_whitespace().count() as u32);
    assert_eq!(draft.warnings, [DraftWarning::TooShort { min: 150 }]);
}

#[test]
fn content_decides_the_type_not_the_extension() {
    let (_dir, path) = temp("bai.txt", &fs::read(fixture("chu.pdf")).unwrap());
    assert_eq!(import(&path).unwrap().source, SourceKind::Pdf);
}

#[test]
fn scanned_pdf_has_no_text() {
    assert_eq!(rejected(&fixture("anh-quet.pdf")), ErrorKind::PdfHasNoText);
}

#[test]
fn locked_pdf_is_reported_as_locked() {
    assert_eq!(rejected(&fixture("khoa.pdf")), ErrorKind::PdfLocked);
}

#[test]
fn legacy_font_pdf_is_flagged_as_garbled() {
    let draft = import(&fixture("phong-cu.pdf")).unwrap();
    assert!(
        draft.warnings.contains(&DraftWarning::LooksGarbled),
        "{}",
        draft.text
    );
}

#[test]
fn vni_and_mojibake_are_flagged_but_clean_text_is_not() {
    let garbled = |text: &str| {
        draft_from_text(String::new(), text, SourceKind::Paste)
            .warnings
            .contains(&DraftWarning::LooksGarbled)
    };
    assert!(garbled(
        "Baø Tö daäy töø sôùm ñeå ra chôï. Trôøi coøn môø söông."
    ));
    assert!(garbled("BÃ  TÆ° dáº\u{AD}y tá»« sá»›m Ä‘á»ƒ ra chá»£."));
    assert!(!garbled(
        "«Đường làng» rộng 3 m², ông Müller nói: “Ồ, đẹp quá!” – rồi đi."
    ));
}

#[test]
fn file_over_ten_megabytes_is_refused_unread() {
    let (_dir, path) = temp("to.pdf", b"khong phai pdf");
    let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap();
    assert_eq!(MAX_FILE_BYTES, 10 * 1024 * 1024);
    assert_eq!(
        rejected(&path),
        ErrorKind::FileTooLarge {
            max_bytes: MAX_FILE_BYTES
        }
    );
}

#[test]
fn broken_and_cut_off_files_are_corrupt() {
    for name in ["chu.pdf", "trang.png", "trang.jpg"] {
        let whole = fs::read(fixture(name)).unwrap();
        for keep in [9, 40, whole.len() / 2] {
            let (_dir, path) = temp(name, &whole[..keep]);
            assert_eq!(rejected(&path), ErrorKind::CorruptFile, "{name} {keep}");
        }
    }
}

#[test]
fn unknown_missing_and_special_files_are_refused() {
    let (dir, path) = temp("bai.docx", b"PK\x03\x04 khong ho tro");
    assert_eq!(rejected(&path), ErrorKind::UnsupportedFile);
    assert_eq!(rejected(dir.path()), ErrorKind::UnsupportedFile);
    assert_eq!(
        rejected(&dir.path().join("khong-co")),
        ErrorKind::CorruptFile
    );
}

#[test]
fn huge_image_dimensions_are_refused_before_decoding() {
    let mut bomb = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bomb.extend(60_000u32.to_be_bytes());
    bomb.extend(60_000u32.to_be_bytes());
    bomb.extend(b"\x08\x02\0\0\0\0\0\0\0\0\0\0\0IEND\xaeB`\x82");
    let (_dir, path) = temp("bom.png", &bomb);
    assert_eq!(rejected(&path), ErrorKind::UnsupportedFile);
}

#[test]
fn image_without_text_reports_no_text() {
    // PNG trắng 64×64.
    let (_dir, path) = temp("trong.png", include_bytes!("fixtures/trang-trong.png"));
    assert_eq!(rejected(&path), ErrorKind::NoTextFound);
}

#[test]
fn cancel_stops_recognition_within_two_seconds() {
    // Cho qua lần kiểm đầu để hủy đúng lúc đang nhận dạng.
    let asked = Cell::new(0);
    let start = Instant::now();
    let result = import_file(&fixture("trang.png"), &|| {
        asked.set(asked.get() + 1);
        asked.get() > 1
    });
    assert_eq!(result, Err(Failure::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn pasted_nfd_text_is_normalized_and_length_is_flagged() {
    let draft = draft_from_text("t".into(), "Tie\u{302}\u{301}ng", SourceKind::Paste);
    assert_eq!(draft.text, "Ti\u{1ebf}ng");
    let words = |n| draft_from_text("t".into(), &"chữ ".repeat(n), SourceKind::Paste);
    assert_eq!(words(149).words, 149);
    assert_eq!(words(149).warnings, [DraftWarning::TooShort { min: 150 }]);
    assert!(words(150).warnings.is_empty());
    assert!(words(1500).warnings.is_empty());
    assert_eq!(words(1501).warnings, [DraftWarning::TooLong { max: 1500 }]);
}
