use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_contract::{Command, ErrorKind, Event, JobId, ReadClue};
use rc_fake::{Fake, Scenario};

/// Bọc `Fake` để ghi lại lệnh nhập tệp và những việc mà giao diện yêu cầu hủy.
#[derive(Default)]
struct CancelSpy {
    fake: Fake,
    import_job: Mutex<Option<JobId>>,
    cancelled: Mutex<Vec<JobId>>,
}

impl ReadClue for CancelSpy {
    fn submit(&self, cmd: Command) -> JobId {
        let is_import = matches!(cmd, Command::ImportFile { .. });
        let job = self.fake.submit(cmd);
        if is_import {
            *self.import_job.lock().unwrap() = Some(job);
        }
        job
    }

    fn cancel(&self, job: JobId) {
        self.cancelled.lock().unwrap().push(job);
        self.fake.cancel(job);
    }

    fn drain_events(&self) -> Vec<Event> {
        self.fake.drain_events()
    }

    fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.fake.set_waker(waker);
    }
}

fn open_import_tab(backend: Arc<dyn ReadClue>) -> Harness<'static, ReadClueApp> {
    let mut app = ReadClueApp::new(backend);
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();
    harness
}

#[test]
fn import_preserves_draft_when_save_fails() {
    let fake = Arc::new(Fake::new());
    let mut harness = open_import_tab(fake.clone());

    let title = "Bài đọc thử lỗi";
    let body = "Một hai ba bốn năm sáu bảy tám chín mười.";
    harness.state_mut().import.title = title.to_owned();
    harness.state_mut().import.text = body.to_owned();
    harness.run();

    // Lưu bị lỗi độ dài (ngắn hơn MIN_WORDS) hoặc lỗi Backend
    fake.fail_next(ErrorKind::Storage);
    harness.get_by_label("Lưu bài đọc").click();
    harness.run();

    assert_eq!(
        harness.state().import.title,
        title,
        "khi lưu lỗi phải giữ nguyên tiêu đề bản nháp"
    );
    assert_eq!(
        harness.state().import.text,
        body,
        "khi lưu lỗi phải giữ nguyên nội dung bản nháp"
    );
    assert!(
        harness
            .query_by_label_contains("Không thể lưu hoặc đọc dữ liệu")
            .is_some(),
        "phải hiện thông báo lỗi tiếng Việt"
    );
}

#[test]
fn import_shows_draft_warnings_and_saves_valid_document() {
    let fake = Arc::new(Fake::new());
    let mut harness = open_import_tab(fake);

    harness.state_mut().import.title = "Bài ngắn".to_owned();
    harness.state_mut().import.text = "Chỉ có vài chữ thôi.".to_owned();
    harness.run();

    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("ngắn hơn mức tối thiểu")
            .is_some(),
        "bản nháp quá ngắn phải hiện cảnh báo tiếng Việt"
    );

    // Chèn nội dung đủ dài rồi lưu thành công (MIN_WORDS = 150 trong rc-fake)
    let enough_words = (0..180)
        .map(|i| format!("từ{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    harness.state_mut().import.title = "Bài đọc hợp lệ".to_owned();
    harness.state_mut().import.text = enough_words;
    harness.run();

    harness.get_by_label("Lưu bài đọc").click();
    harness.run();
    assert!(
        harness.query_by_label_contains("Đã lưu bài đọc").is_some(),
        "phải báo lưu thành công; notice={:?} busy={}",
        harness.state().import.notice,
        harness.state().import.busy
    );
    assert!(
        harness.query_by_label_contains("Bài đọc hợp lệ").is_some(),
        "bài vừa lưu phải xuất hiện trong danh sách bài đọc"
    );
}

#[test]
fn import_file_can_be_cancelled_and_keeps_draft() {
    let spy = Arc::new(CancelSpy::default());
    let mut harness = open_import_tab(spy.clone());

    harness.state_mut().import.title = "Bản nháp cũ".to_owned();
    harness.state_mut().import.text = "Nội dung đang sửa dở cần giữ nguyên.".to_owned();
    harness.state_mut().import.file_path = "/tmp/sample.png".to_owned();
    harness.run();

    // Bước đủ dài để việc nhập không thể tự xong trong lúc test chạy. Khi việc còn
    // chạy, luồng nền gọi vẽ lại vào thời điểm bất kỳ, nên dùng `run_steps` chứ không
    // dùng `run` (chờ giao diện đứng yên trong số bước giới hạn).
    spy.fake.set_scenario(Scenario::Slow {
        step: Duration::from_secs(600),
    });
    harness.get_by_label("Nhập từ tệp").click();
    harness.run_steps(2);
    harness.get_by_label("Ghi đè bản nháp").click();
    harness.run_steps(4);

    let import_job = spy
        .import_job
        .lock()
        .unwrap()
        .expect("phải gửi lệnh nhập tệp");
    assert!(harness.state().import.busy, "đang nhập thì form phải bận");
    assert!(
        harness.query_by_label("Hủy").is_some(),
        "đang nhập tệp phải có nút Hủy"
    );
    harness.get_by_label("Hủy").click();
    harness.run_steps(4);

    assert_eq!(
        *spy.cancelled.lock().unwrap(),
        [import_job],
        "bấm Hủy phải hủy đúng việc nhập tệp"
    );
    assert!(!harness.state().import.busy, "hủy xong form phải hết bận");
    assert!(
        harness.query_by_label("Hủy").is_none(),
        "hủy xong không còn nút Hủy"
    );
    assert_eq!(
        harness.state().import.notice,
        None,
        "không được nạp bản nháp mới"
    );
    assert_eq!(harness.state().import.title, "Bản nháp cũ");
    assert_eq!(
        harness.state().import.text,
        "Nội dung đang sửa dở cần giữ nguyên."
    );
}
