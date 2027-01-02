use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_contract::{Command, Event, JobId, ReadClue};
use rc_fake::Fake;

/// Bọc `Fake` để ghi lại mọi lệnh giao diện thật sự gửi xuống backend.
struct SpyBackend {
    inner: Fake,
    commands: Mutex<Vec<Command>>,
}

impl SpyBackend {
    fn new() -> Self {
        Self {
            inner: Fake::new(),
            commands: Mutex::new(Vec::new()),
        }
    }

    fn count_generate(&self) -> usize {
        self.commands
            .lock()
            .unwrap()
            .iter()
            .filter(|c| matches!(c, Command::GenerateQuiz { .. }))
            .count()
    }

    fn count_export_set(&self) -> usize {
        self.commands
            .lock()
            .unwrap()
            .iter()
            .filter(|c| matches!(c, Command::ExportSet { .. }))
            .count()
    }

    fn count_sign_out(&self) -> usize {
        self.commands
            .lock()
            .unwrap()
            .iter()
            .filter(|c| matches!(c, Command::SignOut { .. }))
            .count()
    }

    fn last_consent_version(&self) -> Option<u32> {
        self.commands.lock().unwrap().iter().rev().find_map(|c| {
            if let Command::RecordConsent { notice_version, .. } = c {
                Some(*notice_version)
            } else {
                None
            }
        })
    }
}

impl ReadClue for SpyBackend {
    fn submit(&self, cmd: Command) -> JobId {
        self.commands.lock().unwrap().push(cmd.clone());
        self.inner.submit(cmd)
    }

    fn cancel(&self, job: JobId) {
        self.inner.cancel(job);
    }

    fn drain_events(&self) -> Vec<Event> {
        self.inner.drain_events()
    }

    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.inner.set_waker(wake);
    }
}

fn enter_adult_area(spy: Arc<SpyBackend>) -> Harness<'static, ReadClueApp> {
    let mut app = ReadClueApp::new(spy);
    app.active_tab = Tab::Adult;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1080.0, 2600.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    // Xác nhận từ 18 tuổi trở lên rồi vào khu người lớn
    harness
        .get_by_label_contains("Tôi xác nhận từ 18 tuổi")
        .click();
    harness.run();
    harness.get_by_label("Vào khu người lớn").click();
    harness.run();
    harness
}

#[test]
fn adult_never_sends_generate_quiz_without_consent() {
    let spy = Arc::new(SpyBackend::new());
    let mut harness = enter_adult_area(spy.clone());

    // Claude Code đang ở trạng thái Sẵn sàng nhưng chưa đồng ý: nút Tạo câu hỏi bị vô hiệu hóa
    assert!(
        harness
            .query_by_label_contains("Cần xác nhận đồng ý trước khi tạo câu hỏi")
            .is_some(),
        "phải nói rõ cần đồng ý trước khi tạo câu hỏi"
    );

    // Gọi trực tiếp hàm tạo cũng KHÔNG được gửi GenerateQuiz khi chưa đồng ý
    let sent = harness.state_mut().adult.try_build_generate_cmd();
    assert!(
        sent.is_none(),
        "chưa đồng ý thì tuyệt đối không được tạo lệnh GenerateQuiz"
    );
    assert_eq!(spy.count_generate(), 0);

    // Xem trước nội dung và ghi nhận đồng ý
    harness.get_by_label("Xem trước nội dung gửi").click();
    harness.run();
    assert!(
        harness.query_by_label_contains("Nội dung sẽ gửi").is_some(),
        "phải hiện bản xem trước nội dung gửi AI"
    );

    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản này")
        .click();
    harness.run();
    harness.get_by_label("Ghi nhận đồng ý").click();
    harness.run();

    // Giờ mới tạo câu hỏi được
    harness.get_by_label("Tạo câu hỏi").click();
    harness.run();
    assert_eq!(spy.count_generate(), 1);
}

#[test]
fn adult_blocks_export_while_pending_questions_exist_then_exports_after_review() {
    let spy = Arc::new(SpyBackend::new());
    let mut harness = enter_adult_area(spy.clone());

    // Đồng ý và tạo một bộ nháp AI (Claude Code đã sẵn sàng trong rc-fake)
    // Phải xem trước nội dung gửi trước khi đồng ý (#4)
    harness.get_by_label("Xem trước nội dung gửi").click();
    harness.run();
    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản")
        .click();
    harness.run();
    harness.get_by_label("Ghi nhận đồng ý").click();
    harness.run();
    harness.get_by_label("Tạo câu hỏi").click();
    harness.run_steps(3);

    // Mở bộ nháp vừa tạo để duyệt (bộ nháp AI được xếp đầu)
    harness
        .get_all_by_label("Mở duyệt")
        .next()
        .expect("có nút Mở duyệt")
        .click();
    harness.run_steps(2);

    assert!(
        harness.query_by_label_contains("câu chờ duyệt").is_some(),
        "còn câu chờ duyệt phải cảnh báo và khóa nút xuất"
    );
    assert!(
        harness.state().adult.try_build_export_cmd().is_none(),
        "còn câu chờ duyệt thì tuyệt đối không được gửi ExportSet"
    );
    assert_eq!(spy.count_export_set(), 0);

    // Duyệt toàn bộ câu chờ
    let total_pending = harness
        .state()
        .adult
        .review_set
        .as_ref()
        .expect("đã mở bộ duyệt")
        .questions
        .len();
    for _ in 0..total_pending {
        harness
            .get_all_by_label("Duyệt")
            .next()
            .expect("còn nút Duyệt")
            .click();
        harness.run_steps(3);
    }

    assert!(
        harness.state().adult.try_build_export_cmd().is_some(),
        "sau khi duyệt hết phải cho phép xuất; pending={} total_pending={}",
        harness.state().adult.pending_count(),
        total_pending
    );
    harness.get_by_label("Xuất file .readclue").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Xuất file .readclue").click();
    harness.run();
    assert_eq!(spy.count_export_set(), 1);
    assert!(
        harness
            .query_by_label_contains("Đã xuất bộ câu hỏi")
            .is_some(),
        "phải hiện xác nhận xuất file thành công"
    );
}

#[test]
fn adult_api_key_consent_names_provider_retention_fallback_and_uses_version() {
    let spy = Arc::new(SpyBackend::new());
    let mut harness = enter_adult_area(spy.clone());

    harness.get_by_label("Khóa API Anthropic").click();
    harness.run();

    // Thông báo nêu rõ tên nhà cung cấp, thời gian giữ dữ liệu và mô hình dự phòng (#2)
    assert!(
        harness
            .query_all_by_label_contains("Anthropic")
            .next()
            .is_some(),
        "thông báo đồng ý phải nêu tên nhà cung cấp Anthropic"
    );
    assert!(
        harness.query_by_label_contains("30 ngày").is_some(),
        "với API key phải nói rõ thời gian giữ dữ liệu 30 ngày"
    );
    assert!(
        harness.query_by_label_contains("tối đa 30 ngày").is_none(),
        "claude-opus-5-6 bắt buộc giữ 30 ngày, không viết 'tối đa 30 ngày'"
    );
    assert!(
        harness.query_by_label_contains("cần đối chiếu").is_none(),
        "đã đối chiếu xong tài liệu Anthropic, phải bỏ đoạn 'cần đối chiếu'"
    );
    assert!(
        harness.query_by_label_contains("2 năm").is_some(),
        "phải nêu rõ nội dung bị gắn cờ an toàn có thể được giữ tới 2 năm"
    );
    assert!(
        harness.query_by_label_contains("7 năm").is_some(),
        "phải nêu rõ điểm phân loại an toàn của nội dung bị gắn cờ có thể được giữ tới 7 năm"
    );
    assert!(
        harness.query_by_label_contains("điểm phân loại").is_some(),
        "phải nói rõ mục được giữ tới 7 năm là điểm phân loại an toàn"
    );
    assert!(
        harness
            .query_by_label_contains("mô hình dự phòng")
            .is_some(),
        "với API key phải nói rõ câu trả lời có thể đến từ mô hình dự phòng"
    );
    assert!(
        harness.query_by_label_contains("Claude khác").is_some(),
        "phải nêu rõ mô hình dự phòng là một mô hình Claude khác"
    );

    // Chưa xem trước thì chưa đồng ý được (#4)
    assert!(
        !harness.state().adult.can_record_consent(),
        "chưa xem trước nội dung gửi thì chưa được ghi nhận đồng ý"
    );

    // Xem trước rồi đồng ý
    harness.get_by_label("Xem trước nội dung gửi").click();
    harness.run();
    assert!(
        harness.state().adult.can_record_consent(),
        "đã xem trước đúng bài + engine thì được phép đồng ý"
    );
    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản")
        .click();
    harness.run();
    harness.get_by_label("Ghi nhận đồng ý").click();
    harness.run();

    assert_eq!(
        rc_contract::CONSENT_NOTICE_VERSION,
        3,
        "đổi chữ thông báo nên phải tăng phiên bản từ 2 lên 3"
    );
    assert_eq!(
        spy.last_consent_version(),
        Some(3),
        "phải gửi đúng hằng số phiên bản thông báo mới (3)"
    );
}

#[test]
fn adult_preview_shows_full_text_and_resets_when_switching_engine_or_document() {
    let spy = Arc::new(SpyBackend::new());
    let mut harness = enter_adult_area(spy.clone());

    // Tạo một bài dài > 300 ký tự có dấu mốc ở cuối bài để kiểm không bị cắt ở 240 ký tự (#4)
    let marker = "DAU-MOC-CUOI-BAI-READCLUE-B4";
    let mut long_text = (0..180)
        .map(|i| format!("câu{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    long_text.push(' ');
    long_text.push_str(marker);
    harness.send_save_document_for_test("Bài dài kiểm xem trước", &long_text);
    harness.run_steps(3);

    harness.get_by_label("Bài dài kiểm xem trước").click();
    harness.run();
    harness.get_by_label("Xem trước nội dung gửi").click();
    harness.run();

    assert!(
        harness.query_by_label_contains(marker).is_some(),
        "bản xem trước phải hiện toàn bộ văn bản, không cắt ở 240 ký tự"
    );

    // Tick đồng ý rồi đổi engine -> ô đồng ý và bản xem trước phải đặt lại (#10)
    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản")
        .click();
    harness.run();
    assert!(harness.state().adult.consent_checked);
    assert!(harness.state().adult.outbound_preview.is_some());

    harness.get_by_label("Khóa API Anthropic").click();
    harness.run();
    assert!(
        !harness.state().adult.consent_checked,
        "đổi engine phải bỏ tick ô đồng ý"
    );
    assert!(
        harness.state().adult.outbound_preview.is_none(),
        "đổi engine phải xóa bản xem trước cũ"
    );

    // Xem lại và tick ở bài dài, sau đó đổi sang bài khác -> cũng phải đặt lại (#10)
    harness.get_by_label("Xem trước nội dung gửi").click();
    harness.run();
    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản")
        .click();
    harness.run();
    harness
        .get_all_by_label("Vườn rau trên sân trường")
        .next()
        .expect("nút chọn bài Vườn rau trên sân trường")
        .click();
    harness.run();
    assert!(
        !harness.state().adult.consent_checked,
        "đổi bài đọc phải bỏ tick ô đồng ý"
    );
    assert!(
        harness.state().adult.outbound_preview.is_none(),
        "đổi bài đọc phải xóa bản xem trước cũ"
    );
}

#[test]
fn adult_cli_sign_out_requires_confirmation() {
    let spy = Arc::new(SpyBackend::new());
    let mut harness = enter_adult_area(spy.clone());

    harness.get_by_label("Đăng xuất").click();
    harness.run();
    assert_eq!(
        spy.count_sign_out(),
        0,
        "bấm Đăng xuất lần đầu chưa được gửi lệnh SignOut ngay"
    );
    assert!(
        harness
            .query_by_label_contains("đăng xuất tài khoản trên cả máy")
            .is_some(),
        "phải giải thích đăng xuất CLI sẽ ảnh hưởng toàn bộ máy"
    );

    // Hủy thì giữ nguyên chưa gửi lệnh
    harness.get_by_label("Hủy").click();
    harness.run();
    assert_eq!(spy.count_sign_out(), 0);

    // Bấm lại và xác nhận thì mới gửi SignOut
    harness.get_by_label("Đăng xuất").click();
    harness.run();
    harness.get_by_label("Xác nhận đăng xuất").click();
    harness.run();
    assert_eq!(spy.count_sign_out(), 1);
}

#[test]
fn adult_default_export_path_is_absolute_in_user_home() {
    let app = ReadClueApp::new(Arc::new(Fake::new()));
    let path = std::path::Path::new(&app.adult.export_path);
    assert!(
        path.is_absolute(),
        "đường xuất bộ câu hỏi mặc định phải là đường dẫn tuyệt đối, đang là: {}",
        app.adult.export_path
    );
}

trait TestExt {
    fn send_save_document_for_test(&mut self, title: &str, text: &str);
}

impl TestExt for Harness<'static, ReadClueApp> {
    fn send_save_document_for_test(&mut self, title: &str, text: &str) {
        self.state_mut().send(Command::SaveDocument {
            title: title.to_owned(),
            text: text.to_owned(),
            source: rc_contract::SourceKind::Paste,
        });
    }
}
