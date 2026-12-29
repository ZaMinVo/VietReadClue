use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::ReadClueApp;
use rc_app::strings::error_message;
use rc_contract::{AppError, ErrorKind};
use rc_fake::{Fake, Scenario, all_error_kinds};

#[test]
fn every_error_kind_has_vietnamese_message_and_next_step() {
    let kinds = all_error_kinds();
    assert_eq!(kinds.len(), 31, "đủ 31 biến thể ErrorKind");

    for kind in &kinds {
        let msg = error_message(kind);
        assert!(
            !msg.title.trim().is_empty(),
            "thiếu tiêu đề tiếng Việt cho {kind:?}"
        );
        assert!(
            !msg.next_step.trim().is_empty(),
            "thiếu việc làm tiếp cho {kind:?}"
        );
        assert_ne!(
            msg.title,
            format!("{kind:?}"),
            "không được trả tên Debug cho {kind:?}"
        );
    }
}

#[test]
fn shell_shows_vietnamese_error_banner_when_backend_fails() {
    let fake = Arc::new(Fake::new());
    fake.set_scenario(Scenario::Fail(AppError {
        kind: ErrorKind::Offline,
        retryable: true,
    }));
    let expected = error_message(&ErrorKind::Offline);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(960.0, 680.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    assert!(
        harness.query_by_label_contains(&expected.title).is_some(),
        "phải hiện tiêu đề lỗi: {}",
        expected.title
    );
    assert!(
        harness
            .query_by_label_contains(&expected.next_step)
            .is_some(),
        "phải hiện hướng xử lý: {}",
        expected.next_step
    );
}

#[test]
fn shell_renders_bundled_set_list_on_first_open_with_be_vietnam_pro() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(960.0, 680.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    assert!(harness.query_by_label_contains("ReadClue").is_some());
    assert!(
        harness
            .query_all_by_label_contains("Vườn rau trên sân trường")
            .next()
            .is_some(),
        "mở lần đầu phải thấy bài kèm sẵn"
    );
    assert!(
        harness.query_by_label_contains("Bài kèm sẵn").is_some(),
        "phải có nhãn Bài kèm sẵn"
    );
}

#[test]
fn fatal_error_window_renders_title_and_detail() {
    let app = rc_app::FatalErrorApp::new(
        "Không mở được cơ sở dữ liệu",
        "Chi tiết lỗi mẫu: không thể ghi vào thư mục dữ liệu.",
    );
    let mut harness = Harness::builder()
        .with_size(egui::vec2(520.0, 260.0))
        .build_ui_state(|ui, a: &mut rc_app::FatalErrorApp| a.render_ui(ui), app);
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Không mở được cơ sở dữ liệu")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("Chi tiết lỗi mẫu")
            .is_some()
    );
    assert!(harness.query_by_label("Đóng").is_some());
}
