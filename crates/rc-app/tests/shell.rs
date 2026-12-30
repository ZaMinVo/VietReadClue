use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::ReadClueApp;
use rc_app::strings::error_message;
use rc_app::theme;
use rc_contract::{AppError, ErrorKind};
use rc_fake::{Fake, Scenario, all_error_kinds};

#[test]
fn every_error_kind_has_vietnamese_message_and_next_step() {
    let kinds = all_error_kinds();
    assert_eq!(kinds.len(), 32, "đủ 32 biến thể ErrorKind");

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

    assert!(harness.query_by_label_contains("VietReadClue").is_some());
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
fn display_name_and_error_strings_use_vietreadclue() {
    assert_eq!(rc_app::APP_DISPLAY_NAME, "VietReadClue");
    assert_eq!(rc_app::FATAL_WINDOW_TITLE, "VietReadClue — Lỗi khởi động");
    for kind in &all_error_kinds() {
        let msg = error_message(kind);
        let combined = format!("{} {}", msg.title, msg.next_step);
        if combined.contains("ReadClue") {
            assert!(
                !combined.replace("VietReadClue", "").contains("ReadClue"),
                "câu lỗi cho {kind:?} vẫn còn tên cũ ReadClue: {combined}"
            );
        }
    }
}

#[test]
fn header_renders_horizontal_logo_at_least_24px_tall() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(960.0, 680.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    let node = harness
        .query_by_label("VietReadClue")
        .expect("logo ngang ở đầu app phải có nhãn truy cập VietReadClue");
    assert!(
        node.rect().height() >= 24.0,
        "logo phải cao >= 24 px, hiện tại: {}",
        node.rect().height()
    );
    let expected_ratio = 347.0 / 64.0;
    let actual_ratio = node.rect().width() / node.rect().height();
    assert!(
        (actual_ratio - expected_ratio).abs() < 0.15,
        "logo không được méo: expected ratio {expected_ratio:.2}, got {actual_ratio:.2}"
    );
}

#[test]
fn brand_assets_and_contrast_ratios_meet_spec() {
    let icon = theme::load_app_icon().expect("nạp được icon cửa sổ");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);

    assert_eq!(theme::ACCENT, egui::Color32::from_rgb(0x37, 0x32, 0x7f));
    assert_eq!(theme::MINT, egui::Color32::from_rgb(0x8f, 0xe3, 0xb0));
    assert_eq!(theme::BG_PAGE, egui::Color32::from_rgb(0xee, 0xed, 0xf9));
    assert_eq!(
        theme::TEXT_PRIMARY,
        egui::Color32::from_rgb(0x19, 0x16, 0x40)
    );
    assert_eq!(theme::TEXT_MUTED, egui::Color32::from_rgb(0x5b, 0x58, 0x75));
    assert_eq!(theme::OK_TEXT, egui::Color32::from_rgb(0x1c, 0x6b, 0x45));
    assert_eq!(theme::ERR_TEXT, egui::Color32::from_rgb(0xa3, 0x26, 0x2f));
    assert_eq!(theme::EVIDENCE_BG, theme::MINT);
    assert_eq!(theme::EVIDENCE_TEXT, theme::TEXT_PRIMARY);
    assert_eq!(theme::EVIDENCE_UNDERLINE, theme::ACCENT);

    let pairs = [
        (
            "TEXT_PRIMARY on BG_PAGE",
            theme::TEXT_PRIMARY,
            theme::BG_PAGE,
        ),
        (
            "TEXT_PRIMARY on BG_CARD",
            theme::TEXT_PRIMARY,
            theme::BG_CARD,
        ),
        (
            "TEXT_PRIMARY on BG_HEADER",
            theme::TEXT_PRIMARY,
            theme::BG_HEADER,
        ),
        (
            "TEXT_PRIMARY on EVIDENCE_BG",
            theme::EVIDENCE_TEXT,
            theme::EVIDENCE_BG,
        ),
        ("TEXT_PRIMARY on OK_BG", theme::TEXT_PRIMARY, theme::OK_BG),
        ("TEXT_PRIMARY on ERR_BG", theme::TEXT_PRIMARY, theme::ERR_BG),
        (
            "TEXT_PRIMARY on WARN_BG",
            theme::TEXT_PRIMARY,
            theme::WARN_BG,
        ),
        ("TEXT_MUTED on BG_PAGE", theme::TEXT_MUTED, theme::BG_PAGE),
        ("TEXT_MUTED on BG_CARD", theme::TEXT_MUTED, theme::BG_CARD),
        ("WHITE on ACCENT", egui::Color32::WHITE, theme::ACCENT),
        ("MINT on ACCENT", theme::MINT, theme::ACCENT),
        ("ACCENT on ACCENT_SOFT", theme::ACCENT, theme::ACCENT_SOFT),
        ("ACCENT on BG_HEADER", theme::ACCENT, theme::BG_HEADER),
        ("OK_TEXT on OK_BG", theme::OK_TEXT, theme::OK_BG),
        ("OK_TEXT on BG_CARD", theme::OK_TEXT, theme::BG_CARD),
        ("ERR_TEXT on ERR_BG", theme::ERR_TEXT, theme::ERR_BG),
        ("ERR_TEXT on BG_CARD", theme::ERR_TEXT, theme::BG_CARD),
        ("WARN_TEXT on WARN_BG", theme::WARN_TEXT, theme::WARN_BG),
    ];
    for (name, fg, bg) in pairs {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= 4.5,
            "cặp màu {name} chỉ đạt {ratio:.2}:1 (< 4.5:1)"
        );
    }
}

fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f64 {
    fn rel_lum(c: egui::Color32) -> f64 {
        let ch = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }
    let la = rel_lum(a);
    let lb = rel_lum(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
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
