//! Scenario "Xem trước" của change `fix-phone-masking`.

mod support;

use rc_contract::*;
use support::{App, Clock};

#[test]
fn preview_masks_spaced_slashes_and_keeps_the_stored_text() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::shipped(&dir.path().join("readclue.db"), Clock::new());
    app.adult();
    let filler = "chữ ".repeat(200);
    let original = format!("Gọi 0912 / 345 / 678 nhé. {filler}hết.");
    let Reply::Document(document) = app.done(Command::SaveDocument {
        title: "Bài thử".into(),
        text: original.clone(),
        source: SourceKind::Paste,
    }) else {
        panic!("không lưu được bài")
    };

    let reply = app.done(Command::PreviewOutbound {
        document: document.id,
        engine: EngineId::ClaudeCode,
    });

    // Kiểm bài đã lưu trước, để lỗi che số không che mất lỗi sửa bài gốc.
    let Reply::Document(stored) = app.done(Command::GetDocument { id: document.id }) else {
        panic!("không đọc lại được bài")
    };
    assert_eq!(stored.text, original);
    let Reply::Outbound(preview) = reply else {
        panic!("không có bản xem trước")
    };
    assert_eq!(
        (preview.text, preview.masked),
        (format!("Gọi XXXX / XXX / XXX nhé. {filler}hết."), 1)
    );
}
