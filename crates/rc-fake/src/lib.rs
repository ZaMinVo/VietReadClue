//! Cài đặt giả của `ReadClue` để làm giao diện và test: không mạng, không đĩa,
//! không mô hình. Dữ liệu cố định, chỉ sống trong bộ nhớ.
//!
//! Khác bản thật: không chuẩn hóa NFC, không đọc hay ghi file, không đổi mức,
//! không xếp lịch thật (ngày ôn cố định), thống kê là số cố định.

mod data;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use rc_contract::*;

pub use data::all_error_kinds;

/// Cách các lệnh gửi sau đó được xử lý.
#[derive(Debug, Clone)]
pub enum Scenario {
    /// Sự kiện có đủ ngay khi `submit` trả về.
    Succeed,
    /// Chạy trên luồng nền, mỗi bước cách nhau `step`; hủy được.
    Slow { step: Duration },
    /// Mọi lệnh trả lỗi này.
    Fail(AppError),
}

type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct Fake {
    state: Arc<Mutex<State>>,
}

impl Fake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_scenario(&self, scenario: Scenario) {
        lock(&self.state).scenario = scenario;
    }

    /// Chỉ lệnh kế tiếp trả lỗi loại này.
    pub fn fail_next(&self, kind: ErrorKind) {
        lock(&self.state).fail_next = Some(kind);
    }
}

impl ReadClue for Fake {
    fn submit(&self, cmd: Command) -> JobId {
        let mut s = lock(&self.state);
        s.last_job += 1;
        let job = JobId(s.last_job);
        let is_ai = matches!(cmd, Command::GenerateQuiz { .. });

        let early = if let Some(kind) = s.fail_next.take() {
            Err(error(kind))
        } else if let Scenario::Fail(e) = &s.scenario {
            Err(e.clone())
        } else if is_ai && s.ai_job.is_some() {
            Err(error(ErrorKind::Busy))
        } else {
            s.check(&cmd).map_err(error)
        };

        match (early, s.scenario.clone()) {
            (Err(e), _) => s.push(job, EventBody::Failed(e)),
            (Ok(()), Scenario::Slow { step }) => {
                s.pending.insert(job);
                if is_ai {
                    s.ai_job = Some(job);
                }
                drop(s);
                let state = self.state.clone();
                thread::spawn(move || run_slowly(&state, job, cmd, step));
                return job;
            }
            (Ok(()), _) => {
                for p in progress(&cmd) {
                    s.push(job, EventBody::Progress(p));
                }
                s.finish(job, cmd);
            }
        }
        drop(s);
        wake(&self.state);
        job
    }

    fn cancel(&self, job: JobId) {
        let mut s = lock(&self.state);
        if !s.pending.remove(&job) {
            return;
        }
        if s.ai_job == Some(job) {
            s.ai_job = None;
        }
        s.push(job, EventBody::Cancelled);
        drop(s);
        wake(&self.state);
    }

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut lock(&self.state).events)
    }

    fn set_waker(&self, waker: Waker) {
        lock(&self.state).waker = Some(waker);
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gọi ngoài khóa để waker được phép gọi lại `drain_events`.
fn wake(state: &Mutex<State>) {
    let waker = lock(state).waker.clone();
    if let Some(waker) = waker {
        waker();
    }
}

fn run_slowly(state: &Mutex<State>, job: JobId, cmd: Command, step: Duration) {
    let mut steps: Vec<Option<Progress>> = progress(&cmd).into_iter().map(Some).collect();
    if steps.is_empty() {
        steps.push(None);
    }
    for p in steps {
        let mut s = lock(state);
        if !s.pending.contains(&job) {
            return;
        }
        if let Some(p) = p {
            s.push(job, EventBody::Progress(p));
            drop(s);
            wake(state);
        } else {
            drop(s);
        }
        thread::sleep(step);
    }
    let mut s = lock(state);
    if !s.pending.remove(&job) {
        return;
    }
    if s.ai_job == Some(job) {
        s.ai_job = None;
    }
    s.finish(job, cmd);
    drop(s);
    wake(state);
}

fn progress(cmd: &Command) -> Vec<Progress> {
    match cmd {
        Command::GenerateQuiz { .. } => vec![
            Progress::Stage(Stage::Generating { round: 1 }),
            Progress::Stage(Stage::Checking { done: 0, total: 5 }),
            Progress::Stage(Stage::Saving),
        ],
        Command::ImportFile { .. } => vec![
            Progress::Stage(Stage::Reading),
            Progress::Stage(Stage::Recognizing),
        ],
        Command::SignIn { .. } => vec![Progress::WaitingForPerson(SignInPrompt::Terminal)],
        _ => Vec::new(),
    }
}

fn error(kind: ErrorKind) -> AppError {
    let retryable = matches!(
        kind,
        ErrorKind::Offline
            | ErrorKind::RateLimited { .. }
            | ErrorKind::TimedOut
            | ErrorKind::BadModelOutput
            | ErrorKind::NoUsableQuestions { .. }
            | ErrorKind::Busy
            | ErrorKind::EngineCrashed
    );
    AppError { kind, retryable }
}

struct Set {
    id: SetId,
    document: DocumentId,
    title: String,
    bundled: bool,
    items: Vec<ReviewItem>,
}

impl Set {
    fn count(&self, status: ReviewStatus) -> u32 {
        self.items.iter().filter(|i| i.status == status).count() as u32
    }

    fn origin(&self) -> SetOrigin {
        if self.bundled {
            SetOrigin::Bundled
        } else if self.count(ReviewStatus::Pending) == 0 && self.count(ReviewStatus::Approved) > 0 {
            SetOrigin::AdultApproved
        } else {
            SetOrigin::AiDraft
        }
    }

    fn summary(&self) -> SetSummary {
        SetSummary {
            id: self.id,
            document: self.document,
            title: self.title.clone(),
            origin: self.origin(),
            questions: self.items.len() as u32 - self.count(ReviewStatus::Rejected),
            approved: self.count(ReviewStatus::Approved),
            ai_generated: true,
        }
    }

    fn view(&self, item: &ReviewItem) -> QuestionView {
        QuestionView {
            id: item.id,
            document: self.document,
            stem: item.content.stem.clone(),
            options: item.content.options.clone(),
            level: item.content.level,
            origin: self.origin(),
            ai_generated: true,
        }
    }
}

struct State {
    // hàng đợi việc
    last_job: u64,
    seq: u64,
    events: Vec<Event>,
    pending: HashSet<JobId>,
    ai_job: Option<JobId>,
    waker: Option<Waker>,
    scenario: Scenario,
    fail_next: Option<ErrorKind>,
    // dữ liệu
    last_id: u128,
    adult: bool,
    consented: HashSet<EngineId>,
    engines: Vec<(EngineId, EngineState)>,
    documents: Vec<Document>,
    sets: Vec<Set>,
    /// Câu trả lời đầu tiên của mỗi câu trong từng lượt.
    sessions: HashMap<SessionId, (SessionKind, HashMap<QuestionId, Option<AnswerResult>>)>,
    mistakes: Vec<QuestionId>,
}

impl Default for State {
    fn default() -> Self {
        let mut s = State {
            last_job: 0,
            seq: 0,
            events: Vec::new(),
            pending: HashSet::new(),
            ai_job: None,
            waker: None,
            scenario: Scenario::Succeed,
            fail_next: None,
            last_id: 0,
            adult: false,
            consented: HashSet::new(),
            engines: data::engines(),
            documents: Vec::new(),
            sets: Vec::new(),
            sessions: HashMap::new(),
            mistakes: Vec::new(),
        };
        let document = s.add_document(data::TITLE.into(), data::TEXT.into(), SourceKind::Bundled);
        s.add_set(&document, Level::NhanBiet, true);
        s
    }
}

impl State {
    fn push(&mut self, job: JobId, body: EventBody) {
        self.seq += 1;
        self.events.push(Event {
            job,
            seq: self.seq,
            body,
        });
    }

    fn finish(&mut self, job: JobId, cmd: Command) {
        let body = match self.apply(cmd) {
            Ok(reply) => EventBody::Done(reply),
            Err(kind) => EventBody::Failed(error(kind)),
        };
        self.push(job, body);
    }

    fn uuid(&mut self) -> Uuid {
        self.last_id += 1;
        Uuid::from_u128(self.last_id)
    }

    fn add_document(&mut self, title: String, text: String, source: SourceKind) -> Document {
        let document = Document {
            id: DocumentId(self.uuid()),
            title,
            text,
            source,
        };
        self.documents.push(document.clone());
        document
    }

    fn add_set(&mut self, document: &Document, level: Level, bundled: bool) -> SetId {
        let id = SetId(self.uuid());
        let items = data::questions(&document.text, level, bundled, || self.uuid());
        self.sets.push(Set {
            id,
            document: document.id,
            title: document.title.clone(),
            bundled,
            items,
        });
        id
    }

    fn document(&self, id: DocumentId) -> Result<&Document, ErrorKind> {
        self.documents
            .iter()
            .find(|d| d.id == id)
            .ok_or(ErrorKind::NotFound)
    }

    fn set(&self, id: SetId) -> Result<&Set, ErrorKind> {
        self.sets
            .iter()
            .find(|s| s.id == id)
            .ok_or(ErrorKind::NotFound)
    }

    fn item(&self, id: QuestionId) -> Result<(&Set, &ReviewItem), ErrorKind> {
        self.sets
            .iter()
            .find_map(|s| s.items.iter().find(|i| i.id == id).map(|i| (s, i)))
            .ok_or(ErrorKind::NotFound)
    }

    fn engine_state(&mut self, id: EngineId) -> Result<&mut EngineState, ErrorKind> {
        self.engines
            .iter_mut()
            .find(|(e, _)| *e == id)
            .map(|(_, state)| state)
            .filter(|state| **state != EngineState::NotInThisBuild)
            .ok_or(ErrorKind::NotInThisBuild)
    }

    /// Điều kiện phải đúng trước khi một việc bắt đầu.
    fn check(&mut self, cmd: &Command) -> Result<(), ErrorKind> {
        use Command as C;
        let adult_only = matches!(
            cmd,
            C::ListEngines
                | C::SignIn { .. }
                | C::SignOut { .. }
                | C::SetApiKey { .. }
                | C::PreviewOutbound { .. }
                | C::RecordConsent { .. }
                | C::RevokeConsent { .. }
                | C::GenerateQuiz { .. }
                | C::GetSetForReview { .. }
                | C::ReviewQuestion { .. }
                | C::ExportSet { .. }
        );
        if adult_only && !self.adult {
            return Err(ErrorKind::AdultRequired);
        }
        if let C::GenerateQuiz {
            document, engine, ..
        } = cmd
        {
            self.document(*document)?;
            if *self.engine_state(*engine)? != EngineState::Ready {
                return Err(ErrorKind::NotSignedIn);
            }
            if !self.consented.contains(engine) {
                return Err(ErrorKind::ConsentRequired);
            }
        }
        Ok(())
    }

    /// Thay đổi dữ liệu chỉ xảy ra ở đây, nên job bị hủy không để lại gì.
    fn apply(&mut self, cmd: Command) -> Result<Reply, ErrorKind> {
        use Command as C;
        Ok(match cmd {
            C::ImportText { title, text } => {
                Reply::Draft(data::draft(title, text, SourceKind::Paste))
            }
            C::ImportFile { path } => {
                let title = path.file_stem().unwrap_or_default().to_string_lossy();
                let mut draft = data::draft(title.into(), data::TEXT.into(), SourceKind::Image);
                draft.warnings.push(DraftWarning::OcrNeedsCheck);
                Reply::Draft(draft)
            }
            C::SaveDocument {
                title,
                text,
                source,
            } => {
                let words = data::words(&text);
                if !(data::MIN_WORDS..=data::MAX_WORDS).contains(&words) {
                    return Err(ErrorKind::TextLength {
                        words,
                        min: data::MIN_WORDS,
                        max: data::MAX_WORDS,
                    });
                }
                Reply::Document(self.add_document(title, text, source))
            }
            C::ListDocuments => Reply::Documents(
                self.documents
                    .iter()
                    .map(|d| DocumentSummary {
                        id: d.id,
                        title: d.title.clone(),
                        words: data::words(&d.text),
                        sets: self.sets.iter().filter(|s| s.document == d.id).count() as u32,
                        source: d.source,
                    })
                    .collect(),
            ),
            C::GetDocument { id } => Reply::Document(self.document(id)?.clone()),
            C::DeleteDocument { id } => {
                if self.document(id)?.source == SourceKind::Bundled && !self.adult {
                    return Err(ErrorKind::AdultRequired);
                }
                self.documents.retain(|d| d.id != id);
                self.sets.retain(|s| s.document != id);
                let mut mistakes = std::mem::take(&mut self.mistakes);
                mistakes.retain(|q| self.item(*q).is_ok());
                self.mistakes = mistakes;
                Reply::Unit
            }
            C::EnterAdultArea { attested_18_plus } => {
                if !attested_18_plus {
                    return Err(ErrorKind::AdultRequired);
                }
                self.adult = true;
                Reply::Unit
            }
            C::LeaveAdultArea => {
                self.adult = false;
                Reply::Unit
            }
            C::ListEngines => Reply::Engines(
                self.engines
                    .iter()
                    .map(|(id, state)| EngineStatus {
                        id: *id,
                        state: *state,
                        consented: self.consented.contains(id),
                        cli: data::cli(*id, *state),
                    })
                    .collect(),
            ),
            C::SignIn { engine } | C::SetApiKey { engine, .. } => {
                *self.engine_state(engine)? = EngineState::Ready;
                Reply::Unit
            }
            C::SignOut { engine } => {
                *self.engine_state(engine)? = EngineState::SignedOut;
                Reply::Unit
            }
            C::PreviewOutbound { document, engine } => {
                self.engine_state(engine)?;
                Reply::Outbound(OutboundPreview {
                    provider: data::provider(engine).into(),
                    text: self.document(document)?.text.clone(),
                    masked: 0,
                })
            }
            C::RecordConsent { engine, .. } => {
                self.consented.insert(engine);
                Reply::Unit
            }
            C::RevokeConsent { engine } => {
                self.consented.remove(&engine);
                Reply::Unit
            }
            C::GenerateQuiz {
                document, level, ..
            } => {
                let document = self.document(document)?.clone();
                let set = self.add_set(&document, level, false);
                Reply::Generated(Generated {
                    set,
                    kept: self.set(set)?.items.len() as u32,
                    dropped: vec![(DropReason::EvidenceNotFound, 1)],
                })
            }
            C::ListSets => Reply::Sets(
                self.sets
                    .iter()
                    .filter(|s| self.adult || s.origin() != SetOrigin::AiDraft)
                    .map(Set::summary)
                    .collect(),
            ),
            C::GetSetForReview { id } => {
                let set = self.set(id)?;
                Reply::SetForReview(ReviewSet {
                    summary: set.summary(),
                    questions: set.items.clone(),
                })
            }
            C::ReviewQuestion { id, decision } => {
                let item = self
                    .sets
                    .iter_mut()
                    .flat_map(|s| s.items.iter_mut())
                    .find(|i| i.id == id)
                    .ok_or(ErrorKind::NotFound)?;
                match decision {
                    Decision::Approve => item.status = ReviewStatus::Approved,
                    Decision::Reject => item.status = ReviewStatus::Rejected,
                    Decision::Edit(content) => {
                        item.content = content;
                        item.status = ReviewStatus::Pending;
                    }
                }
                Reply::Unit
            }
            C::ExportSet { id, path } => {
                let set = self.set(id)?;
                let pending = set.count(ReviewStatus::Pending);
                if pending > 0 {
                    return Err(ErrorKind::NotAllApproved { pending });
                }
                if set.count(ReviewStatus::Approved) == 0 {
                    return Err(ErrorKind::SetInvalid);
                }
                Reply::Exported { path, bytes: 2048 }
            }
            C::ImportSet { .. } => {
                // Nhập lại không tạo bản thứ hai và không đổi trạng thái duyệt.
                let title = data::IMPORTED_TITLE;
                let id = match self.sets.iter().find(|s| s.title == title) {
                    Some(set) if set.origin() == SetOrigin::AiDraft && !self.adult => {
                        return Err(ErrorKind::AdultRequired);
                    }
                    Some(set) => set.id,
                    None => {
                        let document =
                            self.add_document(title.into(), data::TEXT.into(), SourceKind::SetFile);
                        let id = self.add_set(&document, Level::NhanBiet, false);
                        for item in self.sets.iter_mut().filter(|s| s.id == id) {
                            item.items
                                .iter_mut()
                                .for_each(|i| i.status = ReviewStatus::Approved);
                        }
                        id
                    }
                };
                Reply::SetSummary(self.set(id)?.summary())
            }
            C::StartPractice { set } => {
                let set = self.set(set)?;
                if set.origin() == SetOrigin::AiDraft {
                    return Err(ErrorKind::NotAllApproved {
                        pending: set.count(ReviewStatus::Pending),
                    });
                }
                let questions = set
                    .items
                    .iter()
                    .filter(|i| i.status != ReviewStatus::Rejected)
                    .take(5)
                    .map(|i| set.view(i))
                    .collect();
                Reply::Session(self.open_session(SessionKind::Practice, questions))
            }
            C::StartReview => {
                let questions = self
                    .mistakes
                    .iter()
                    .filter_map(|id| self.item(*id).ok())
                    .take(5)
                    .map(|(set, item)| {
                        let mut view = set.view(item);
                        view.options.reverse();
                        view
                    })
                    .collect();
                Reply::Session(self.open_session(SessionKind::Review, questions))
            }
            C::SubmitAnswer {
                session,
                question,
                option,
            } => Reply::Answer(self.answer(session, question, option)?),
            C::ReportQuestion { id, .. } => {
                self.item(id)?;
                self.mistakes.retain(|q| *q != id);
                Reply::Unit
            }
            C::GetAnalytics => Reply::Analytics(Analytics {
                answered: self
                    .sessions
                    .values()
                    .flat_map(|(_, answers)| answers.values())
                    .flatten()
                    .count() as u32,
                by_level: vec![
                    (
                        Level::NhanBiet,
                        Rate::Percent {
                            correct: 7,
                            answered: 10,
                        },
                    ),
                    (Level::ThongHieu, Rate::NotEnough { answered: 4 }),
                    (Level::VanDung, Rate::NotEnough { answered: 0 }),
                ],
                by_kind: vec![
                    (Kind::MainIdea, Rate::NotEnough { answered: 2 }),
                    (
                        Kind::Detail,
                        Rate::Percent {
                            correct: 7,
                            answered: 10,
                        },
                    ),
                    (Kind::Inference, Rate::NotEnough { answered: 9 }),
                    (Kind::Vocabulary, Rate::NotEnough { answered: 0 }),
                ],
                due_reviews: self.mistakes.len() as u32,
            }),
            C::DownloadModel { .. } | C::DeleteModel => return Err(ErrorKind::NotInThisBuild),
            C::ExportStudentData { path } => Reply::Exported { path, bytes: 1024 },
            C::DeleteStudentData => {
                self.sessions.clear();
                self.mistakes.clear();
                Reply::Unit
            }
        })
    }

    fn open_session(&mut self, kind: SessionKind, questions: Vec<QuestionView>) -> SessionView {
        let id = SessionId(self.uuid());
        let answers = questions.iter().map(|q| (q.id, None)).collect();
        self.sessions.insert(id, (kind, answers));
        SessionView {
            id,
            kind,
            questions,
        }
    }

    fn answer(
        &mut self,
        session: SessionId,
        question: QuestionId,
        option: OptionId,
    ) -> Result<AnswerResult, ErrorKind> {
        let content = self.item(question)?.1.content.clone();
        let (kind, answers) = self.sessions.get_mut(&session).ok_or(ErrorKind::NotFound)?;
        let slot = answers.get_mut(&question).ok_or(ErrorKind::NotFound)?;
        if let Some(first) = slot {
            return Ok(first.clone());
        }
        if !content.options.iter().any(|o| o.id == option) {
            return Err(ErrorKind::NotFound);
        }
        let correct = option == content.correct;
        let result = AnswerResult {
            correct,
            correct_option: content.correct,
            explanation: content.explanation,
            evidence: content.evidence,
            level_after: content.level,
            next_review: (!correct).then(data::next_review).flatten(),
        };
        *slot = Some(result.clone());
        if !correct && !self.mistakes.contains(&question) {
            self.mistakes.push(question);
        } else if correct && *kind == SessionKind::Review {
            self.mistakes.retain(|q| *q != question);
        }
        Ok(result)
    }
}
