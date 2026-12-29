//! Các lỗi trong docs/qa/review-service-api.md.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::thread;
use std::time::{Duration, Instant};

use rc_ai::{AiFailure, AiRequest, CancelFlag, Engine};
use rc_contract::*;
use rc_service::{Engines, Service};
use support::*;

/// Chặn mọi lần gọi tới khi test mở cổng; cố ý không nghe cờ hủy, để việc có
/// dừng hay không là do lõi.
#[derive(Default)]
struct Gate {
    entered: AtomicU32,
    open: AtomicBool,
}

impl Gate {
    fn pass(&self) {
        self.entered.fetch_add(1, SeqCst);
        wait_until(|| self.open.load(SeqCst));
    }
}

fn wait_until(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20), "chờ quá lâu");
        thread::sleep(Duration::from_millis(2));
    }
}

struct Gated {
    gate: Arc<Gate>,
    answered_by: Option<String>,
}

impl Engine for Gated {
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        self.gate.pass();
        ScriptedEngine.complete(req, cancel)
    }

    fn answered_by(&self) -> Option<String> {
        self.answered_by.clone()
    }
}

#[derive(Default)]
struct Held {
    engine: Arc<Gate>,
    store: Arc<Gate>,
    writes: AtomicU32,
    answered_by: Option<String>,
}

impl Engines for Held {
    fn state(&self, _: EngineId, _: &CancelFlag) -> EngineState {
        EngineState::Ready
    }

    fn sign_in(
        &self,
        _: EngineId,
        _: &CancelFlag,
        _: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        Ok(())
    }

    fn sign_out(&self, _: EngineId) -> Result<(), AppError> {
        self.store.pass();
        self.writes.fetch_add(1, SeqCst);
        Ok(())
    }

    fn set_api_key(&self, _: EngineId, _: SecretString) -> Result<(), AppError> {
        self.store.pass();
        self.writes.fetch_add(1, SeqCst);
        Ok(())
    }

    fn engine(&self, _: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        let engine = Gated {
            gate: self.engine.clone(),
            answered_by: self.answered_by.clone(),
        };
        Ok((Arc::new(engine), Some("configured".into())))
    }
}

fn wait(service: &Service, job: JobId) -> EventBody {
    let start = Instant::now();
    loop {
        for event in service.drain_events() {
            if event.job == job && !matches!(event.body, EventBody::Progress(_)) {
                return event.body;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(20), "job không xong");
        thread::sleep(Duration::from_millis(2));
    }
}

fn run(service: &Service, cmd: Command) -> EventBody {
    let job = service.submit(cmd);
    wait(service, job)
}

/// Đang ở khu người lớn, đã đồng ý cho Claude Code, có một bài.
fn setup(db: &Path, engines: Arc<Held>) -> (Service, DocumentId) {
    support::skip_bundled(db);
    let service = Service::open(db, engines).unwrap();
    run(
        &service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );
    run(
        &service,
        Command::RecordConsent {
            engine: EngineId::ClaudeCode,
            notice_version: CONSENT_NOTICE_VERSION,
        },
    );
    let text = (0..160)
        .map(|i| format!("chữ{i}."))
        .collect::<Vec<_>>()
        .join(" ");
    let saved = run(
        &service,
        Command::SaveDocument {
            title: "Bài".into(),
            text,
            source: SourceKind::Paste,
        },
    );
    let EventBody::Done(Reply::Document(document)) = saved else {
        panic!("{saved:?}")
    };
    (service, document.id)
}

fn generate(document: DocumentId) -> Command {
    Command::GenerateQuiz {
        document,
        engine: EngineId::ClaudeCode,
        level: Level::NhanBiet,
    }
}

/// Chạy `stop` khi engine đang ở lần gọi đầu; việc phải bị hủy, không gọi
/// thêm và không lưu nháp.
fn stopped_by(stop: Command) {
    let dir = tempfile::tempdir().unwrap();
    let engines = Arc::new(Held::default());
    let (service, document) = setup(&dir.path().join("a.db"), engines.clone());
    let job = service.submit(generate(document));
    wait_until(|| engines.engine.entered.load(SeqCst) == 1);
    let stopper = service.submit(stop);

    let mut events = Vec::new();
    wait_until(|| {
        events.extend(service.drain_events());
        events
            .iter()
            .any(|e| e.job == stopper && matches!(e.body, EventBody::Done(_)))
    });
    let ends: Vec<_> = events
        .iter()
        .filter(|e| e.job == job && !matches!(e.body, EventBody::Progress(_)))
        .map(|e| e.body.clone())
        .collect();
    engines.engine.open.store(true, SeqCst);
    assert_eq!(ends, [EventBody::Cancelled], "việc AI phải bị hủy ngay");

    // Đóng lõi chờ luồng engine thoát, nên số lần gọi sau đó là số cuối.
    drop(service);
    assert_eq!(engines.engine.entered.load(SeqCst), 1, "gọi thêm engine");
    let drafts: i64 = rusqlite::Connection::open(dir.path().join("a.db"))
        .unwrap()
        .query_row("SELECT COUNT(*) FROM question_set", [], |row| row.get(0))
        .unwrap();
    assert_eq!(drafts, 0, "đã lưu nháp");
}

#[test]
fn leaving_the_adult_area_cancels_the_running_ai_job() {
    stopped_by(Command::LeaveAdultArea);
}

#[test]
fn revoking_consent_cancels_the_running_ai_job() {
    stopped_by(Command::RevokeConsent {
        engine: EngineId::ClaudeCode,
    });
}

#[test]
fn revoking_another_engine_leaves_the_running_job_alone() {
    let dir = tempfile::tempdir().unwrap();
    let engines = Arc::new(Held::default());
    let (service, document) = setup(&dir.path().join("a.db"), engines.clone());
    let job = service.submit(generate(document));
    wait_until(|| engines.engine.entered.load(SeqCst) == 1);
    run(
        &service,
        Command::RevokeConsent {
            engine: EngineId::Codex,
        },
    );
    engines.engine.open.store(true, SeqCst);
    assert!(matches!(wait(&service, job), EventBody::Done(_)));
}

fn exported_model(answered_by: Option<&str>) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let engines = Arc::new(Held {
        answered_by: answered_by.map(Into::into),
        ..Held::default()
    });
    engines.engine.open.store(true, SeqCst);
    let (service, document) = setup(&dir.path().join("a.db"), engines);
    let made = run(&service, generate(document));
    let EventBody::Done(Reply::Generated(made)) = made else {
        panic!("{made:?}")
    };
    let EventBody::Done(Reply::SetForReview(review)) =
        run(&service, Command::GetSetForReview { id: made.set })
    else {
        panic!()
    };
    for item in review.questions {
        run(
            &service,
            Command::ReviewQuestion {
                id: item.id,
                decision: Decision::Approve,
            },
        );
    }
    let path = dir.path().join("b.readclue");
    run(
        &service,
        Command::ExportSet {
            id: made.set,
            path: path.clone(),
        },
    );
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    file.pointer("/provenance/model")
        .expect("file có provenance.model")
        .as_str()
        .map(Into::into)
}

#[test]
fn provenance_names_the_model_that_answered() {
    assert_eq!(exported_model(Some("du-phong")), Some("du-phong".into()));
    assert_eq!(exported_model(None), Some("configured".into()));
}

/// Kho khóa đã bắt đầu ghi thì không hủy được nữa: phải báo `Done`, không
/// được báo `Cancelled` rồi vẫn ghi.
fn cancel_while_writing(cmd: Command) {
    let dir = tempfile::tempdir().unwrap();
    let engines = Arc::new(Held::default());
    let (service, _) = setup(&dir.path().join("a.db"), engines.clone());
    let job = service.submit(cmd);
    wait_until(|| engines.store.entered.load(SeqCst) == 1);
    service.cancel(job);
    engines.store.open.store(true, SeqCst);
    assert_eq!(wait(&service, job), EventBody::Done(Reply::Unit));
    assert_eq!(engines.writes.load(SeqCst), 1);
}

#[test]
fn cancelling_a_key_save_in_progress_does_not_report_cancelled() {
    cancel_while_writing(Command::SetApiKey {
        engine: EngineId::ApiKeyAnthropic,
        key: SecretString::from("test-not-a-key".to_owned()),
    });
}

#[test]
fn cancelling_a_sign_out_in_progress_does_not_report_cancelled() {
    cancel_while_writing(Command::SignOut {
        engine: EngineId::ClaudeCode,
    });
}

/// Duyệt 5 câu, làm 1 câu, rồi trả về (app, dir, set, file cũ, câu sẽ bỏ).
fn prepared() -> (App, tempfile::TempDir, SetId, PathBuf, QuestionId) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("a.db"));
    let (_, set) = app.draft();
    app.approve_all(set);
    let old = dir.path().join("cu.readclue");
    app.done(Command::ExportSet {
        id: set,
        path: old.clone(),
    });
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], false);
    let question = app.review_set(set).questions[4].id;
    (app, dir, set, old, question)
}

fn reject(app: &App, id: QuestionId) {
    app.done(Command::ReviewQuestion {
        id,
        decision: Decision::Reject,
    });
}

fn still_rejected(app: &App, set: SetId, question: QuestionId) {
    let sets = app.sets();
    assert_eq!(sets.len(), 1, "không được tạo bộ mới");
    assert_eq!(sets[0].id, set);
    let item = app
        .review_set(set)
        .questions
        .into_iter()
        .find(|i| i.id == question)
        .unwrap();
    assert_eq!(item.status, ReviewStatus::Rejected, "câu đã bỏ vẫn bỏ");
    assert_eq!(app.analytics().answered, 1, "lịch sử giữ nguyên");
}

#[test]
fn reimport_old_file_after_reject() {
    let (app, _dir, set, old, question) = prepared();
    reject(&app, question);
    app.done(Command::ImportSet { path: old });
    still_rejected(&app, set, question);
}

#[test]
fn reimport_file_exported_after_reject() {
    let (app, dir, set, _old, question) = prepared();
    reject(&app, question);
    let new = dir.path().join("moi.readclue");
    app.done(Command::ExportSet {
        id: set,
        path: new.clone(),
    });
    app.done(Command::ImportSet { path: new });
    still_rejected(&app, set, question);
}

#[test]
fn reimport_does_not_approve_a_set_whose_questions_were_all_rejected() {
    let (app, _dir, set, old, _) = prepared();
    for item in app.review_set(set).questions {
        reject(&app, item.id);
    }
    app.done(Command::ImportSet { path: old });
    let sets = app.sets();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].origin, SetOrigin::AiDraft);
}

#[test]
fn deleted_student_data_is_not_left_in_the_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("a.db");
    let app = App::open(&db);
    let (_, set) = app.draft();
    app.approve_all(set);
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], false);
    app.done(Command::ReportQuestion {
        id: session.questions[1].id,
        reason: ReportReason::WrongAnswer,
    });
    let id = session.id.0.to_string();
    let present = || {
        std::fs::read(&db)
            .unwrap()
            .windows(id.len())
            .any(|w| w == id.as_bytes())
    };
    assert!(present());
    app.done(Command::DeleteStudentData);
    assert!(!present(), "ID phiên còn nằm trong file CSDL");
}
