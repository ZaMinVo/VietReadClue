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
    harness
        .get_by_label_contains("Tôi đồng ý gửi văn bản này")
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
