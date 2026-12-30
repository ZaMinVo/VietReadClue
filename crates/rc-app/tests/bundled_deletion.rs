//! Scenario giao diện của `openspec/changes/restrict-bundled-deletion`: nút xóa
//! bài kèm sẵn, bước xác nhận và thông báo khi nhập file `.readclue`.

use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_app::strings::error_message;
use rc_contract::*;
use rc_fake::Fake;

/// Bọc `Fake` để ghi lại các bài giao diện yêu cầu xóa.
#[derive(Default)]
struct Spy {
    fake: Fake,
    deleted: Mutex<Vec<DocumentId>>,
}

impl Spy {
    /// Chạy lệnh thẳng xuống bản giả, trước khi mở giao diện.
    fn run(&self, cmd: Command) -> Reply {
        let job = self.fake.submit(cmd);
        let ended = self.fake.drain_events().into_iter().find_map(|e| {
            (e.job == job && !matches!(e.body, EventBody::Progress(_))).then_some(e.body)
        });
        match ended {
            Some(EventBody::Done(reply)) => reply,
            other => panic!("chờ Done, nhận {other:?}"),
        }
    }

    fn deleted(&self) -> Vec<DocumentId> {
        self.deleted.lock().unwrap().clone()
    }

    fn bundled(&self) -> DocumentSummary {
        let Reply::Documents(documents) = self.run(Command::ListDocuments) else {
            panic!("không phải danh sách bài")
        };
        documents
            .into_iter()
            .find(|d| d.source == SourceKind::Bundled)
            .expect("có bài kèm sẵn")
    }
}

impl ReadClue for Spy {
    fn submit(&self, cmd: Command) -> JobId {
        if let Command::DeleteDocument { id } = &cmd {
            self.deleted.lock().unwrap().push(*id);
        }
        self.fake.submit(cmd)
    }

    fn cancel(&self, job: JobId) {
        self.fake.cancel(job);
    }

    fn drain_events(&self) -> Vec<Event> {
        self.fake.drain_events()
    }

    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.fake.set_waker(wake);
    }
}

type Ui = Harness<'static, ReadClueApp>;

fn open(spy: Arc<Spy>, tab: Tab) -> Ui {
    let mut app = ReadClueApp::new(spy);
    app.active_tab = tab;
    let mut ui = Harness::builder()
        .with_size(egui::vec2(1080.0, 2600.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    ui.run();
    ui
}

fn click(ui: &mut Ui, label: &str) {
    ui.get_by_label(label).click();
    ui.run();
}

fn go_to(ui: &mut Ui, tab: Tab) {
    ui.state_mut().active_tab = tab;
    ui.run();
}

fn count(ui: &Ui, label: &str) -> usize {
    ui.query_all_by_label(label).count()
}

fn shows(ui: &Ui, text: &str) -> bool {
    ui.query_all_by_label_contains(text).next().is_some()
}

fn enter_adult_area(ui: &mut Ui) {
    go_to(ui, Tab::Adult);
    ui.get_by_label_contains("Tôi xác nhận từ 18 tuổi").click();
    ui.run();
    click(ui, "Vào khu người lớn");
}

/// Trong khu người lớn, đang hỏi xác nhận xóa bài kèm sẵn (bài duy nhất).
fn asking_to_delete_bundled(spy: &Arc<Spy>) -> Ui {
    let mut ui = open(spy.clone(), Tab::Adult);
    enter_adult_area(&mut ui);
    go_to(&mut ui, Tab::Import);
    click(&mut ui, "Xóa");
    assert_eq!(count(&ui, "Xác nhận xóa"), 1);
    ui
}

#[test]
fn student_sees_a_delete_button_only_on_their_own_document() {
    let spy = Arc::new(Spy::default());
    let bundled = spy.bundled();
    let Reply::Document(own) = spy.run(Command::SaveDocument {
        title: "Bài tự nhập".into(),
        text: "chữ ".repeat(160),
        source: SourceKind::Paste,
    }) else {
        panic!("không lưu được bài")
    };
    let mut ui = open(spy.clone(), Tab::Import);
    assert!(shows(&ui, &bundled.title), "bài kèm sẵn vẫn phải hiện");
    assert!(shows(&ui, "Bài tự nhập"));
    assert_eq!(count(&ui, "Xóa"), 1, "chỉ bài tự nhập có nút Xóa");

    click(&mut ui, "Xóa");
    click(&mut ui, "Xác nhận xóa");
    assert_eq!(spy.deleted(), [own.id]);
    assert!(!shows(&ui, "Bài tự nhập"));
}

#[test]
fn adult_is_told_the_consequences_before_a_bundled_document_is_deleted() {
    let spy = Arc::new(Spy::default());
    let bundled = spy.bundled();
    let mut ui = asking_to_delete_bundled(&spy);

    assert!(shows(&ui, "không tự hồi lại"), "{MISSING_WARNING}");
    assert!(
        shows(&ui, "Bài làm của bài này cũng bị xóa"),
        "{MISSING_WARNING}"
    );
    assert_eq!(spy.deleted(), [], "chưa xác nhận mà đã gửi lệnh xóa");

    click(&mut ui, "Xác nhận xóa");
    assert_eq!(spy.deleted(), [bundled.id]);
    assert!(!shows(&ui, &bundled.title));
}

const MISSING_WARNING: &str = "bước xác nhận chưa nói rõ hậu quả";

#[test]
fn leaving_the_adult_area_closes_the_delete_confirmation() {
    let spy = Arc::new(Spy::default());
    let bundled = spy.bundled();
    let mut ui = asking_to_delete_bundled(&spy);

    go_to(&mut ui, Tab::Adult);
    click(&mut ui, "Rời khu người lớn");
    go_to(&mut ui, Tab::Import);
    assert!(shows(&ui, &bundled.title));
    assert_eq!(count(&ui, "Xác nhận xóa"), 0, "bước xác nhận còn mở");
    assert_eq!(count(&ui, "Xóa"), 0, "học sinh còn thấy nút Xóa");

    // Đóng hẳn, không phải chỉ ẩn: vào lại thì phải bấm "Xóa" từ đầu.
    enter_adult_area(&mut ui);
    go_to(&mut ui, Tab::Import);
    assert_eq!(count(&ui, "Xác nhận xóa"), 0);
    assert_eq!(count(&ui, "Xóa"), 1);
    assert_eq!(spy.deleted(), []);
}

#[test]
fn a_refused_deletion_shows_the_error_and_keeps_the_document() {
    let spy = Arc::new(Spy::default());
    let bundled = spy.bundled();
    let mut ui = asking_to_delete_bundled(&spy);

    spy.fake.fail_next(ErrorKind::AdultRequired);
    click(&mut ui, "Xác nhận xóa");
    assert_eq!(spy.deleted(), [bundled.id]);
    assert!(shows(&ui, &error_message(&ErrorKind::AdultRequired).title));
    assert!(shows(&ui, &bundled.title), "bài phải còn trong danh sách");
    assert_eq!(count(&ui, "Xác nhận xóa"), 0, "bước xác nhận còn mở");
}

/// Bộ đã nhập từ file; `waiting` đưa một câu về chờ duyệt mà không đổi nội dung.
fn import_again(waiting: bool) -> Ui {
    let spy = Arc::new(Spy::default());
    spy.run(Command::EnterAdultArea {
        attested_18_plus: true,
    });
    let path = "/tmp/bo.readclue";
    let Reply::SetSummary(set) = spy.run(Command::ImportSet { path: path.into() }) else {
        panic!("không nhập được")
    };
    if waiting {
        let Reply::SetForReview(review) = spy.run(Command::GetSetForReview { id: set.id }) else {
            panic!("không mở được bộ")
        };
        let item = &review.questions[0];
        spy.run(Command::ReviewQuestion {
            id: item.id,
            decision: Decision::Edit(item.content.clone()),
        });
    }

    let mut ui = open(spy, Tab::Adult);
    enter_adult_area(&mut ui);
    ui.state_mut().adult.import_set_path = path.into();
    ui.run();
    click(&mut ui, "Nhập tệp .readclue");
    ui
}

#[test]
fn importing_a_waiting_set_says_it_is_still_waiting() {
    let ui = import_again(true);
    assert!(!shows(&ui, "Đã nhập"), "bộ chờ duyệt mà báo đã nhập");
    assert!(shows(
        &ui,
        "Bộ này đang chờ duyệt. Nhập file không thay đổi trạng thái duyệt."
    ));
}

#[test]
fn importing_an_approved_set_still_says_imported() {
    let ui = import_again(false);
    assert!(shows(&ui, "Đã nhập"));
    assert!(!shows(&ui, "Nhập file không thay đổi trạng thái duyệt"));
}
