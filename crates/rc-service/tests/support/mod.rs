//! Engine kịch bản và trợ giúp dùng chung cho test của rc-service và `contract_real`.
//! Không gọi AI, không đọc hay ghi kho khóa.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rc_ai::{AiFailure, AiRequest, CancelFlag, Engine};
use rc_contract::*;
use rc_service::{Engines, Service};
use serde_json::{Value, json};

/// Trả đầu ra hợp lệ cho bài đọc bất kỳ mà mỗi chữ chỉ xuất hiện một lần.
pub struct ScriptedEngine;

impl Engine for ScriptedEngine {
    fn complete(&self, req: &AiRequest, _: &CancelFlag) -> Result<String, AiFailure> {
        let input: Value = serde_json::from_str(&req.passage).expect("passage là JSON");
        if input.get("kept_stems").is_some() {
            let text = input["passage"][0]["text"].as_str().unwrap();
            let words: Vec<&str> = text.split_whitespace().collect();
            // Năm câu hỏi khác hẳn nhau, không chia sẻ chữ với phương án.
            let stems = [
                "Alpha bravo charlie?",
                "Delta echo foxtrot?",
                "Golf hotel india?",
                "Juliett kilo lima?",
                "Mike november oscar?",
            ];
            let level = level_of(&req.instructions);
            let questions: Vec<Value> = stems
                .iter()
                .enumerate()
                .map(|(i, stem)| {
                    json!({"stem": stem, "options": ["một", "hai", "ba", "bốn"],
                        "correct_index": 0, "level": level, "kind": "detail",
                        "explanation": "Theo bài.",
                        "evidence": [{"paragraph": 0, "quote": words[i * 3]}]})
                })
                .collect();
            return Ok(json!({ "questions": questions }).to_string());
        }
        let count = input["questions"].as_array().unwrap().len();
        let full = input.get("passage").is_some();
        let answers: Vec<Value> = (0..count)
            .map(|i| {
                let mut answer = json!({"question": i, "answer": 0});
                // Phương án bị xáo hay không, chỉ số của "một" mới là đáp án.
                let options = input["questions"][i]["options"].as_array().unwrap();
                answer["answer"] = json!(options.iter().position(|o| o == "một").unwrap());
                if full {
                    answer["unsuitable"] = json!(false);
                }
                answer
            })
            .collect();
        Ok(json!({ "answers": answers }).to_string())
    }
}

fn level_of(instructions: &str) -> &'static str {
    ["nhan_biet", "thong_hieu", "van_dung"]
        .into_iter()
        .find(|level| instructions.contains(level))
        .expect("chỉ dẫn có mức")
}

/// Không xong cho tới khi bị hủy.
struct HeldEngine;

impl Engine for HeldEngine {
    fn complete(&self, _: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let start = Instant::now();
        while !cancel.is_cancelled() && start.elapsed() < Duration::from_secs(60) {
            thread::sleep(Duration::from_millis(5));
        }
        Err(AiFailure::Cancelled)
    }
}

/// Kho engine giả: Claude Code đã đăng nhập, không chạm CLI hay Keychain.
#[derive(Default)]
pub struct FakeEngines {
    pub hold_next: AtomicBool,
    pub signed_out: AtomicBool,
}

impl Engines for FakeEngines {
    fn state(&self, id: EngineId, _: &CancelFlag) -> EngineState {
        match id {
            EngineId::ClaudeCode | EngineId::ApiKeyAnthropic => {
                if self.signed_out.load(Ordering::SeqCst) {
                    EngineState::SignedOut
                } else {
                    EngineState::Ready
                }
            }
            EngineId::Codex => EngineState::NotInstalled,
            _ => EngineState::NotInThisBuild,
        }
    }

    fn sign_in(
        &self,
        _: EngineId,
        _: &CancelFlag,
        waiting: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        waiting(SignInPrompt::Terminal);
        self.signed_out.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn sign_out(&self, _: EngineId) -> Result<(), AppError> {
        self.signed_out.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn set_api_key(&self, _: EngineId, _: SecretString) -> Result<(), AppError> {
        self.signed_out.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn engine(&self, _: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        if self.hold_next.swap(false, Ordering::SeqCst) {
            Ok((Arc::new(HeldEngine), None))
        } else {
            Ok((Arc::new(ScriptedEngine), Some("scripted".into())))
        }
    }
}

/// Ngày do test điều khiển.
pub struct Clock(pub AtomicI64);

impl Clock {
    pub fn new() -> Arc<Self> {
        Arc::new(Self(AtomicI64::new(0)))
    }

    pub fn today(&self) -> Date {
        (0..self.0.load(Ordering::SeqCst))
            .fold(Date::from_ordinal_date(2026, 360).unwrap(), |day, _| {
                day.next_day().unwrap()
            })
    }
}

/// Xóa các bộ kèm sẵn như người lớn xóa (chúng không hồi lại), để test bắt
/// đầu với thư viện trống.
pub fn skip_bundled(db: &Path) {
    let app = App::shipped(db, Clock::new());
    app.adult();
    for set in app.sets() {
        if set.origin == SetOrigin::Bundled {
            app.done(Command::DeleteDocument { id: set.document });
        }
    }
}

pub struct App {
    pub service: Service,
    pub engines: Arc<FakeEngines>,
    pub clock: Arc<Clock>,
}

impl App {
    pub fn open(db: &Path) -> Self {
        Self::with_clock(db, Clock::new())
    }

    pub fn with_clock(db: &Path, clock: Arc<Clock>) -> Self {
        skip_bundled(db);
        Self::shipped(db, clock)
    }

    /// Mở đúng như người dùng mở: có bài kèm sẵn.
    pub fn shipped(db: &Path, clock: Arc<Clock>) -> Self {
        let engines = Arc::new(FakeEngines::default());
        let today = clock.clone();
        let service = Service::open_with(db, engines.clone(), Arc::new(move || today.today()))
            .expect("mở được cơ sở dữ liệu");
        Self {
            service,
            engines,
            clock,
        }
    }

    pub fn run(&self, cmd: Command) -> EventBody {
        let job = self.service.submit(cmd);
        let start = Instant::now();
        loop {
            for event in self.service.drain_events() {
                if event.job == job && !matches!(event.body, EventBody::Progress(_)) {
                    return event.body;
                }
            }
            assert!(start.elapsed() < Duration::from_secs(20), "job không xong");
            thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn done(&self, cmd: Command) -> Reply {
        match self.run(cmd) {
            EventBody::Done(reply) => reply,
            other => panic!("chờ Done, nhận {other:?}"),
        }
    }

    pub fn error(&self, cmd: Command) -> ErrorKind {
        match self.run(cmd) {
            EventBody::Failed(error) => error.kind,
            other => panic!("chờ Failed, nhận {other:?}"),
        }
    }

    pub fn adult(&self) {
        self.done(Command::EnterAdultArea {
            attested_18_plus: true,
        });
    }

    pub fn save(&self) -> Document {
        match self.done(Command::SaveDocument {
            title: "Bài thử".into(),
            text: (0..160)
                .map(|i| format!("chữ{i}."))
                .collect::<Vec<_>>()
                .join(" "),
            source: SourceKind::Paste,
        }) {
            Reply::Document(document) => document,
            other => panic!("{other:?}"),
        }
    }

    /// Một bộ nháp vừa tạo, đang ở khu người lớn.
    pub fn draft(&self) -> (Document, SetId) {
        self.adult();
        self.done(Command::RecordConsent {
            engine: EngineId::ClaudeCode,
            notice_version: CONSENT_NOTICE_VERSION,
        });
        let document = self.save();
        match self.done(Command::GenerateQuiz {
            document: document.id,
            engine: EngineId::ClaudeCode,
            level: Level::NhanBiet,
        }) {
            Reply::Generated(made) => {
                assert_eq!(made.kept, 5, "{:?}", made.dropped);
                (document, made.set)
            }
            other => panic!("{other:?}"),
        }
    }

    pub fn review_set(&self, id: SetId) -> ReviewSet {
        match self.done(Command::GetSetForReview { id }) {
            Reply::SetForReview(set) => set,
            other => panic!("{other:?}"),
        }
    }

    pub fn approve_all(&self, id: SetId) {
        for item in self.review_set(id).questions {
            self.done(Command::ReviewQuestion {
                id: item.id,
                decision: Decision::Approve,
            });
        }
    }

    pub fn sets(&self) -> Vec<SetSummary> {
        match self.done(Command::ListSets) {
            Reply::Sets(sets) => sets,
            other => panic!("{other:?}"),
        }
    }

    pub fn practice(&self, set: SetId) -> SessionView {
        match self.done(Command::StartPractice { set }) {
            Reply::Session(view) => view,
            other => panic!("{other:?}"),
        }
    }

    pub fn answer(&self, session: SessionId, question: &QuestionView, right: bool) -> AnswerResult {
        let option = question
            .options
            .iter()
            .find(|o| (o.text == "một") == right)
            .unwrap()
            .id;
        match self.done(Command::SubmitAnswer {
            session,
            question: question.id,
            option,
        }) {
            Reply::Answer(answer) => answer,
            other => panic!("{other:?}"),
        }
    }

    pub fn analytics(&self) -> Analytics {
        match self.done(Command::GetAnalytics) {
            Reply::Analytics(analytics) => analytics,
            other => panic!("{other:?}"),
        }
    }
}
