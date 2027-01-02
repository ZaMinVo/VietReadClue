use std::sync::Arc;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::ReadClueApp;
use rc_app::practice::{extract_evidence_slices, highlight_spans};
use rc_contract::{Command, Document, DocumentId, Event, JobId, ReadClue, SourceKind, Span, Uuid};
use rc_fake::Fake;

/// Backend giả luôn giữ job ở trạng thái đang chạy để test trạng thái tải ổn định 100%, không phụ thuộc thời gian.
struct PendingBackend;

impl ReadClue for PendingBackend {
    fn submit(&self, _cmd: Command) -> JobId {
        JobId(1)
    }
    fn cancel(&self, _job: JobId) {}
    fn drain_events(&self) -> Vec<Event> {
        Vec::new()
    }
    fn set_waker(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn evidence_highlight_matches_exact_vietnamese_multiline_quote() {
    let text = "Đầu năm học, lớp của Na được giao một khoảng sân nhỏ.\n\
                Ở đó trước kia chỉ có gạch vỡ và vài chiếc chậu cũ.\n\
                Cô chủ nhiệm đề nghị cả lớp biến góc sân thành vườn rau.";
    let quote = "chỉ có gạch vỡ và vài chiếc chậu cũ.\nCô chủ nhiệm đề nghị";
    let start = text.find(quote).expect("quote exists") as u32;
    let end = start + quote.len() as u32;
    let spans = [Span { start, end }];

    let slices = extract_evidence_slices(text, &spans);
    assert_eq!(slices, vec![quote]);

    let segments = highlight_spans(text, &spans);
    let highlighted: String = segments
        .iter()
        .filter(|s| s.highlighted)
        .map(|s| s.text)
        .collect();
    assert_eq!(highlighted, quote);

    let reconstructed: String = segments.iter().map(|s| s.text).collect();
    assert_eq!(reconstructed, text);
}

#[test]
fn evidence_highlight_handles_invalid_or_out_of_bounds_spans_safely() {
    let text = "Xin chào tiếng Việt ẫ ệ ổ ữ đ Đ.";
    // Start inside a multi-byte char (not char boundary), and end beyond length
    let spans = [Span {
        start: 10,
        end: 999,
    }];
    let slices = extract_evidence_slices(text, &spans);
    assert!(slices.is_empty());

    let segments = highlight_spans(text, &spans);
    let reconstructed: String = segments.iter().map(|s| s.text).collect();
    assert_eq!(reconstructed, text);
}

#[test]
fn practice_does_not_leak_answer_before_submit_and_completes_by_keyboard() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    // Open the bundled practice set
    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();

    assert!(harness.query_by_label_contains("Câu 1/5").is_some());
    assert!(
        harness.query_by_label_contains("Chính xác").is_none()
            && harness.query_by_label_contains("Chưa đúng").is_none(),
        "trước khi trả lời không được hiện đúng/sai"
    );

    // Complete all 5 questions using keyboard (Tab / Space / Enter)
    for idx in 1..=5 {
        let marker = format!("Câu {idx}/5");
        assert!(
            harness.query_by_label_contains(&marker).is_some(),
            "phải đang ở {marker}"
        );

        // Select option A using focus + Space
        harness.get_by_label_contains("A. ").focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();

        // Submit answer using focus + Enter
        harness.get_by_label("Trả lời").focus();
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();

        // Must show verdict + explanation + evidence label
        let has_verdict = harness.query_by_label_contains("Chính xác").is_some()
            || harness.query_by_label_contains("Chưa đúng").is_some();
        assert!(has_verdict, "phải hiện kết quả sau khi trả lời câu {idx}");
        assert!(
            harness
                .query_by_label_contains("Căn cứ trong bài")
                .is_some(),
            "phải hiện phần căn cứ câu {idx}"
        );

        // Next question or summary
        let next_label = if idx < 5 {
            "Câu tiếp theo"
        } else {
            "Xem kết quả"
        };
        harness.get_by_label(next_label).focus();
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
    }

    assert!(
        harness
            .query_by_label_contains("Hoàn thành bài đọc")
            .is_some(),
        "sau 5 câu phải hiện màn tổng kết"
    );
}

#[test]
fn practice_report_question_saves_locally_and_shows_confirmation() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();

    harness.get_by_label_contains("A. ").click();
    harness.run();
    harness.get_by_label("Trả lời").click();
    harness.run();

    harness.get_by_label("Báo câu sai").click();
    harness.run();
    harness.get_by_label_contains("Có hai đáp án đúng").click();
    harness.run();
    harness.get_by_label("Gửi báo cáo").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Gửi báo cáo").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Đã lưu báo cáo trên máy")
            .is_some(),
        "phải xác nhận báo cáo đã lưu cục bộ"
    );
}

#[test]
fn practice_shows_loading_state_while_slow_backend_runs() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(960.0, 680.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(Arc::new(PendingBackend)),
        );
    harness.run();

    assert!(
        harness.query_by_label_contains("Đang tải").is_some(),
        "phải hiện trạng thái đang tải khi backend chưa trả xong"
    );
}

#[test]
fn practice_small_screen_renders_without_panic() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(520.0, 740.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();
    assert!(harness.query_by_label_contains("Câu 1/5").is_some());
    let _ = Document {
        id: DocumentId(Uuid::nil()),
        title: String::new(),
        text: String::new(),
        source: SourceKind::Bundled,
    };
}
