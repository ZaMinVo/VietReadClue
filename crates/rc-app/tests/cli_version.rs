//! Câu báo lỗi phiên bản CLI mà người lớn đọc.

use rc_app::strings::error_message;
use rc_contract::{CLAUDE_MIN_VERSION, ErrorKind};

#[test]
fn a_too_old_cli_says_what_is_installed_what_is_needed_and_how_to_update() {
    let message = error_message(&ErrorKind::CliTooOld {
        found: "2.0.9".into(),
    });
    let text = format!("{} {}", message.title, message.next_step);
    let [major, minor, patch] = CLAUDE_MIN_VERSION;
    assert!(text.contains("2.0.9"), "{text}");
    assert!(text.contains(&format!("{major}.{minor}.{patch}")), "{text}");
    assert!(text.contains("claude update"), "{text}");
}

#[test]
fn an_unreadable_version_does_not_leave_empty_brackets() {
    let message = error_message(&ErrorKind::CliUnmeasured {
        found: String::new(),
    });
    assert!(!message.title.contains("()"), "{}", message.title);
}
