//! Lõi thật của ReadClue: hàng đợi việc trên SQLite (design.md mục 2 và 4).
//!
//! `submit` chỉ xếp hàng. Một luồng giữ cơ sở dữ liệu và chạy lệnh theo thứ tự;
//! việc chậm (engine, đăng nhập, kho khóa) chạy trên luồng riêng rồi báo về.

mod bundled;
mod store;
mod system;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use rc_ai::pipeline::{self, DraftQuiz, mask_passage};
use rc_ai::{AiFailure, CancelFlag, Engine};
use rc_contract::*;

use store::Store;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use system::Finder;
pub use system::{SystemEngines, Terminal};

/// Phần chạm tới CLI, API và kho khóa. Mọi hàm đều chạy ngoài luồng giao diện.
pub trait Engines: Send + Sync {
    fn state(&self, id: EngineId, cancel: &CancelFlag) -> EngineState;

    /// Trạng thái kèm CLI tìm thấy, nếu engine dùng CLI.
    fn status(&self, id: EngineId, cancel: &CancelFlag) -> (EngineState, Option<CliInfo>) {
        (self.state(id, cancel), None)
    }

    fn sign_in(
        &self,
        id: EngineId,
        cancel: &CancelFlag,
        waiting: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure>;

    fn sign_out(&self, id: EngineId) -> Result<(), AppError>;

    fn set_api_key(&self, id: EngineId, key: SecretString) -> Result<(), AppError>;

    /// Engine để tạo câu hỏi, kèm tên mô hình nếu biết.
    fn engine(&self, id: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError>;
}

/// Ngày theo giờ máy.
pub type Today = Arc<dyn Fn() -> Date + Send + Sync>;

type Waker = Arc<dyn Fn() + Send + Sync>;

pub(crate) fn error(kind: ErrorKind) -> AppError {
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

#[derive(Default)]
struct State {
    events: Vec<Event>,
    seq: u64,
    last_job: u64,
    /// Việc chưa bị nhận để ghi: còn hủy được.
    pending: HashMap<JobId, CancelFlag>,
    ai: Option<JobId>,
    threads: Vec<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    waker: Mutex<Option<Waker>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn push(state: &mut State, job: JobId, body: EventBody) {
        state.seq += 1;
        state.events.push(Event {
            job,
            seq: state.seq,
            body,
        });
    }

    /// Gọi ngoài khóa: waker được phép gọi `drain_events`.
    fn wake(&self) {
        let waker = lock(&self.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    fn is_pending(&self, job: JobId) -> bool {
        lock(&self.state).pending.contains_key(&job)
    }

    /// Nhận việc trước khi thay đổi dữ liệu. Sai nghĩa là đã bị hủy.
    fn claim(&self, job: JobId) -> bool {
        lock(&self.state).pending.remove(&job).is_some()
    }

    /// Việc đã xong hoặc đã nhận để ghi thì không làm gì.
    fn cancel(&self, job: JobId) {
        {
            let mut state = lock(&self.state);
            let Some(flag) = state.pending.remove(&job) else {
                return;
            };
            flag.cancel();
            if state.ai == Some(job) {
                state.ai = None;
            }
            Self::push(&mut state, job, EventBody::Cancelled);
        }
        self.wake();
    }

    fn finish(&self, job: JobId, body: EventBody) {
        {
            let mut state = lock(&self.state);
            state.pending.remove(&job);
            if state.ai == Some(job) {
                state.ai = None;
            }
            Self::push(&mut state, job, body);
        }
        self.wake();
    }

    fn reply(&self, job: JobId, result: Result<Reply, AppError>) {
        self.finish(
            job,
            match result {
                Ok(reply) => EventBody::Done(reply),
                Err(error) => EventBody::Failed(error),
            },
        );
    }

    fn progress(&self, job: JobId, progress: Progress) {
        {
            let mut state = lock(&self.state);
            if !state.pending.contains_key(&job) {
                return;
            }
            Self::push(&mut state, job, EventBody::Progress(progress));
        }
        self.wake();
    }
}

struct Generation {
    document: DocumentId,
    engine: EngineId,
    model: Option<String>,
    quiz: DraftQuiz,
}

enum Message {
    Run(JobId, Command, CancelFlag),
    Generated(JobId, Result<Generation, AiFailure>),
    Shutdown,
}

pub struct Service {
    shared: Arc<Shared>,
    queue: mpsc::Sender<Message>,
    worker: Option<JoinHandle<()>>,
}

impl Service {
    /// Mở hoặc tạo cơ sở dữ liệu. Gọi một lần lúc khởi động, có I/O.
    pub fn open(db: &Path, engines: Arc<dyn Engines>) -> Result<Self, AppError> {
        Self::open_with(db, engines, Arc::new(store::local_today))
    }

    /// Như `open`, nhưng nơi gọi quyết định hôm nay là ngày nào.
    pub fn open_with(db: &Path, engines: Arc<dyn Engines>, today: Today) -> Result<Self, AppError> {
        let store = Store::open(db)?;
        let shared = Arc::new(Shared::default());
        let (queue, inbox) = mpsc::channel();
        let mut worker = Worker {
            shared: shared.clone(),
            queue: queue.clone(),
            engines,
            today,
            store,
            adult: false,
            generating: None,
        };
        let worker = thread::Builder::new()
            .name("rc-service".into())
            .spawn(move || {
                while let Ok(message) = inbox.recv() {
                    match message {
                        Message::Run(job, command, cancel) => worker.run(job, command, cancel),
                        Message::Generated(job, result) => worker.generated(job, result),
                        Message::Shutdown => break,
                    }
                }
            })
            .map_err(|_| error(ErrorKind::Storage))?;
        Ok(Self {
            shared,
            queue,
            worker: Some(worker),
        })
    }
}

impl ReadClue for Service {
    fn submit(&self, cmd: Command) -> JobId {
        let cancel = CancelFlag::default();
        let (job, busy) = {
            let mut state = lock(&self.shared.state);
            state.last_job += 1;
            let job = JobId(state.last_job);
            let ai = matches!(cmd, Command::GenerateQuiz { .. });
            let busy = ai && state.ai.is_some();
            if !busy {
                if ai {
                    state.ai = Some(job);
                }
                state.pending.insert(job, cancel.clone());
            }
            (job, busy)
        };
        if busy {
            self.shared
                .finish(job, EventBody::Failed(error(ErrorKind::Busy)));
        } else if self.queue.send(Message::Run(job, cmd, cancel)).is_err() {
            self.shared
                .finish(job, EventBody::Failed(error(ErrorKind::Storage)));
        }
        job
    }

    fn cancel(&self, job: JobId) {
        self.shared.cancel(job);
    }

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut lock(&self.shared.state).events)
    }

    fn set_waker(&self, wake: Waker) {
        *lock(&self.shared.waker) = Some(wake);
    }
}

/// Lệnh đã xếp hàng vẫn được ghi; engine đang chạy bị hủy và được chờ thoát.
impl Drop for Service {
    fn drop(&mut self) {
        for flag in lock(&self.shared.state).pending.values() {
            flag.cancel();
        }
        let _ = self.queue.send(Message::Shutdown);
        let current = thread::current().id();
        if let Some(worker) = self.worker.take()
            && worker.thread().id() != current
        {
            let _ = worker.join();
        }
        let threads = std::mem::take(&mut lock(&self.shared.state).threads);
        for thread in threads {
            if thread.thread().id() != current {
                let _ = thread.join();
            }
        }
    }
}

struct Worker {
    shared: Arc<Shared>,
    queue: mpsc::Sender<Message>,
    engines: Arc<dyn Engines>,
    today: Today,
    store: Store,
    adult: bool,
    /// Việc AI bắt đầu gần nhất; có thể đã xong.
    generating: Option<(JobId, EngineId)>,
}

const ENGINE_IDS: [EngineId; 5] = [
    EngineId::ClaudeCode,
    EngineId::Codex,
    EngineId::ChatGptPlan,
    EngineId::ApiKeyAnthropic,
    EngineId::LocalGemma,
];

fn adult_only(cmd: &Command) -> bool {
    use Command as C;
    matches!(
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
    )
}

impl Worker {
    fn run(&mut self, job: JobId, cmd: Command, cancel: CancelFlag) {
        use Command as C;
        if !self.shared.is_pending(job) {
            return;
        }
        if adult_only(&cmd) && !self.adult {
            return self.shared.reply(job, Err(error(ErrorKind::AdultRequired)));
        }
        match cmd {
            C::GenerateQuiz {
                document,
                engine,
                level,
            } => self.generate(job, document, engine, level, cancel),
            C::ListEngines => match self.store.consented() {
                Err(error) => self.shared.reply(job, Err(error)),
                Ok(consented) => self.side(job, move |engines, _| {
                    let status = ENGINE_IDS
                        .iter()
                        .map(|&id| {
                            let (state, cli) = engines.status(id, &cancel);
                            EngineStatus {
                                id,
                                state,
                                consented: consented.contains(&id),
                                cli,
                            }
                        })
                        .collect();
                    Ok(Reply::Engines(status))
                }),
            },
            // Đọc file không đụng cơ sở dữ liệu và phải hủy được.
            C::ImportFile { path } => self.side(job, move |_, _| {
                match rc_import::import_file(&path, &|| cancel.is_cancelled()) {
                    Ok(draft) => Ok(Reply::Draft(draft)),
                    Err(rc_import::Failure::Cancelled) => Err(AiFailure::Cancelled),
                    Err(rc_import::Failure::Rejected(kind)) => Err(error(kind).into()),
                }
            }),
            C::SignIn { engine } => self.side(job, move |engines, shared| {
                engines.sign_in(engine, &cancel, &mut |prompt| {
                    shared.progress(job, Progress::WaitingForPerson(prompt));
                })?;
                Ok(Reply::Unit)
            }),
            C::SignOut { engine } => self.commit(job, move |engines| engines.sign_out(engine)),
            C::SetApiKey { engine, key } => {
                self.commit(job, move |engines| engines.set_api_key(engine, key))
            }
            command => {
                if !self.shared.claim(job) {
                    return;
                }
                let result = catch_unwind(AssertUnwindSafe(|| self.apply(command)))
                    .unwrap_or_else(|_| Err(error(ErrorKind::Storage)));
                self.shared.reply(job, result);
            }
        }
    }

    /// Việc chậm không đụng cơ sở dữ liệu.
    fn side(
        &mut self,
        job: JobId,
        work: impl FnOnce(&dyn Engines, &Shared) -> Result<Reply, AiFailure> + Send + 'static,
    ) {
        let engines = self.engines.clone();
        let shared = self.shared.clone();
        self.spawn(job, move || {
            let result = catch_unwind(AssertUnwindSafe(|| work(&*engines, &shared)))
                .unwrap_or_else(|_| Err(error(ErrorKind::EngineCrashed).into()));
            // Việc đã bị hủy đã có sự kiện `Cancelled`.
            if shared.claim(job) {
                shared.finish(
                    job,
                    match result {
                        Ok(reply) => EventBody::Done(reply),
                        Err(AiFailure::Cancelled) => EventBody::Cancelled,
                        Err(AiFailure::App(error)) => EventBody::Failed(error),
                    },
                );
            }
        });
    }

    /// Việc chậm làm thay đổi kho khóa hoặc đăng nhập: nhận việc trước khi làm,
    /// nên đã hủy thì không làm, đã làm thì không hủy được nữa.
    fn commit(
        &mut self,
        job: JobId,
        work: impl FnOnce(&dyn Engines) -> Result<(), AppError> + Send + 'static,
    ) {
        let engines = self.engines.clone();
        let shared = self.shared.clone();
        self.spawn(job, move || {
            if !shared.claim(job) {
                return;
            }
            let result = catch_unwind(AssertUnwindSafe(|| work(&*engines)))
                .unwrap_or_else(|_| Err(error(ErrorKind::EngineCrashed)));
            shared.reply(job, result.map(|()| Reply::Unit));
        });
    }

    /// Hủy việc AI đang chạy; `only` giới hạn theo engine.
    fn stop_generation(&mut self, only: Option<EngineId>) {
        if let Some((job, engine)) = self.generating
            && only.is_none_or(|only| only == engine)
        {
            self.shared.cancel(job);
        }
    }

    fn spawn(&mut self, job: JobId, work: impl FnOnce() + Send + 'static) {
        match thread::Builder::new().name("rc-engine".into()).spawn(work) {
            Ok(handle) => {
                let mut state = lock(&self.shared.state);
                state.threads.retain(|thread| !thread.is_finished());
                state.threads.push(handle);
            }
            Err(_) => self.shared.reply(job, Err(error(ErrorKind::EngineCrashed))),
        }
    }

    fn generate(
        &mut self,
        job: JobId,
        document: DocumentId,
        id: EngineId,
        level: Level,
        cancel: CancelFlag,
    ) {
        let prepared = self
            .store
            .document(document)
            .and_then(|d| Ok((d.text, self.store.consented()?.contains(&id))));
        let (text, consented) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return self.shared.reply(job, Err(error)),
        };
        self.generating = Some((job, id));
        let engines = self.engines.clone();
        let shared = self.shared.clone();
        let queue = self.queue.clone();
        self.spawn(job, move || {
            let result = catch_unwind(AssertUnwindSafe(|| {
                let (state, cli) = engines.status(id, &cancel);
                let found = || cli.and_then(|cli| cli.version).unwrap_or_default();
                match state {
                    _ if cancel.is_cancelled() => return Err(AiFailure::Cancelled),
                    EngineState::Ready => {}
                    EngineState::NotInThisBuild => {
                        return Err(error(ErrorKind::NotInThisBuild).into());
                    }
                    EngineState::CliTooOld => {
                        return Err(error(ErrorKind::CliTooOld { found: found() }).into());
                    }
                    EngineState::CliUnmeasured => {
                        return Err(error(ErrorKind::CliUnmeasured { found: found() }).into());
                    }
                    _ => return Err(error(ErrorKind::NotSignedIn).into()),
                }
                // Chưa đồng ý thì không có gì được gửi đi.
                if !consented {
                    return Err(error(ErrorKind::ConsentRequired).into());
                }
                let (engine, model) = engines.engine(id)?;
                let quiz = pipeline::generate(
                    &*engine,
                    &text,
                    level,
                    &cancel,
                    uuid::Uuid::new_v4,
                    |stage| shared.progress(job, Progress::Stage(stage)),
                )?;
                Ok(Generation {
                    document,
                    engine: id,
                    model,
                    quiz,
                })
            }))
            .unwrap_or_else(|_| Err(error(ErrorKind::EngineCrashed).into()));
            let _ = queue.send(Message::Generated(job, result));
        });
    }

    fn generated(&mut self, job: JobId, result: Result<Generation, AiFailure>) {
        if !self.shared.claim(job) {
            return;
        }
        let body = match result {
            Err(AiFailure::Cancelled) => EventBody::Cancelled,
            Err(AiFailure::App(error)) => EventBody::Failed(error),
            Ok(made) => match self.store.add_draft(
                made.document,
                made.engine,
                made.quiz.model.as_deref().or(made.model.as_deref()),
                &made.quiz.questions,
            ) {
                Ok(set) => EventBody::Done(Reply::Generated(Generated {
                    set,
                    kept: made.quiz.questions.len() as u32,
                    dropped: made.quiz.dropped,
                })),
                Err(error) => EventBody::Failed(error),
            },
        };
        self.shared.finish(job, body);
    }

    /// Lệnh chỉ đụng cơ sở dữ liệu và file người dùng chọn.
    fn apply(&mut self, cmd: Command) -> Result<Reply, AppError> {
        use Command as C;
        // Rút quyền thì việc đang gửi bài đi phải dừng, kể cả khi ghi CSDL lỗi.
        match &cmd {
            C::LeaveAdultArea => self.stop_generation(None),
            C::RevokeConsent { engine } => self.stop_generation(Some(*engine)),
            _ => {}
        }
        let today = (self.today)();
        let adult = self.adult;
        let store = &mut self.store;
        Ok(match cmd {
            C::ImportText { title, text } => {
                Reply::Draft(rc_import::draft_from_text(title, &text, SourceKind::Paste))
            }
            // `ImportFile` đã được `run` chuyển sang luồng riêng.
            C::ImportFile { .. } | C::DownloadModel { .. } | C::DeleteModel => {
                return Err(error(ErrorKind::NotInThisBuild));
            }
            C::SaveDocument {
                title,
                text,
                source,
            } => Reply::Document(store.save_document(&title, &text, source)?),
            C::ListDocuments => Reply::Documents(store.documents()?),
            C::GetDocument { id } => Reply::Document(store.document(id)?),
            C::DeleteDocument { id } => {
                store.delete_document(id, adult)?;
                Reply::Unit
            }
            C::EnterAdultArea { attested_18_plus } => {
                if !attested_18_plus {
                    return Err(error(ErrorKind::AdultRequired));
                }
                self.adult = true;
                Reply::Unit
            }
            C::LeaveAdultArea => {
                self.adult = false;
                Reply::Unit
            }
            C::PreviewOutbound { document, engine } => {
                let provider = match engine {
                    EngineId::ClaudeCode | EngineId::ApiKeyAnthropic => "Anthropic",
                    EngineId::Codex => "OpenAI",
                    EngineId::ChatGptPlan | EngineId::LocalGemma => {
                        return Err(error(ErrorKind::NotInThisBuild));
                    }
                };
                let (text, masked) = mask_passage(&store.document(document)?.text);
                Reply::Outbound(OutboundPreview {
                    provider: provider.into(),
                    text,
                    masked,
                })
            }
            C::RecordConsent {
                engine,
                notice_version,
            } => {
                store.record_consent(engine, notice_version)?;
                Reply::Unit
            }
            C::RevokeConsent { engine } => {
                store.revoke_consent(engine)?;
                Reply::Unit
            }
            C::ListSets => Reply::Sets(store.sets(adult)?),
            C::GetSetForReview { id } => Reply::SetForReview(store.review_set(id)?),
            C::ReviewQuestion { id, decision } => {
                store.review(id, decision)?;
                Reply::Unit
            }
            C::ExportSet { id, path } => {
                let bytes = store.export_set(id, &path, today)?;
                Reply::Exported { path, bytes }
            }
            C::ImportSet { path } => Reply::SetSummary(store.import_set(&path, adult)?),
            C::StartPractice { set } => Reply::Session(store.start_practice(set)?),
            C::StartReview => Reply::Session(store.start_review(today)?),
            C::SubmitAnswer {
                session,
                question,
                option,
            } => Reply::Answer(store.answer(session, question, option, today)?),
            C::ReportQuestion { id, reason } => {
                store.report(id, reason)?;
                Reply::Unit
            }
            C::GetAnalytics => Reply::Analytics(store.analytics(today)?),
            C::ExportStudentData { path } => {
                let bytes = store.export_student(&path)?;
                Reply::Exported { path, bytes }
            }
            C::DeleteStudentData => {
                store.delete_student_data()?;
                Reply::Unit
            }
            C::ListEngines
            | C::SignIn { .. }
            | C::SignOut { .. }
            | C::SetApiKey { .. }
            | C::GenerateQuiz { .. } => return Err(error(ErrorKind::Storage)),
        })
    }
}
