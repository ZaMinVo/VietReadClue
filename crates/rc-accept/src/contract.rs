//! Bộ test hợp đồng cho mọi cài đặt của [`ReadClue`] (`design.md` mục 2).
//!
//! Cách dùng: viết một [`Subject`], rồi `assert_eq!(check(factory), [])`.
//! Mỗi phép kiểm nhận một đối tượng mới, chạy trên luồng riêng nên cài đặt bị
//! treo được báo lỗi thay vì làm đứng test. Sau mỗi phép kiểm, mọi sự kiện đã
//! nhận được soát lại theo luật 1 và 5.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use rc_contract::*;

/// Luật 2: sau `cancel`, job kết thúc trong khoảng này.
const CANCEL_LIMIT: Duration = Duration::from_secs(2);
/// Thời gian tối đa cho một job không bị giữ.
const JOB_LIMIT: Duration = Duration::from_secs(10);
/// `submit` và `drain_events` không được chặn lâu hơn mức này.
const CALL_LIMIT: Duration = Duration::from_millis(500);
/// Chờ thêm để bắt sự kiện đến muộn sau sự kiện kết thúc.
const SETTLE: Duration = Duration::from_millis(300);
const CHECK_LIMIT: Duration = Duration::from_secs(30);

/// Một cài đặt đang được kiểm, ở trạng thái mới mở app.
pub trait Subject {
    fn app(&self) -> Arc<dyn ReadClue>;

    /// Engine tạo câu được ngay sau khi vào khu người lớn và đồng ý
    /// (`CONSENT_NOTICE_VERSION`), trả đầu ra hợp lệ cho bài đọc bất kỳ.
    fn engine(&self) -> EngineId;

    /// Gửi một `GenerateQuiz` không tự xong cho tới khi bị hủy (cài đặt thật:
    /// engine kịch bản chặn). Các job gửi sau không bị ảnh hưởng.
    fn submit_held(&self, cmd: Command) -> JobId;
}

pub type Factory = Arc<dyn Fn() -> Box<dyn Subject> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub check: &'static str,
    pub message: String,
}

type Outcome = Result<(), String>;
type Check = fn(&mut Client) -> Outcome;

const CHECKS: &[(&str, Check)] = &[
    ("job_ids_increase", job_ids_increase),
    ("calls_do_not_block", calls_do_not_block),
    ("documents_round_trip", documents_round_trip),
    ("failed_job_leaves_no_data", failed_job_leaves_no_data),
    ("adult_area_is_required", adult_area_is_required),
    (
        "bundled_document_is_deleted_by_adults_only",
        bundled_deletion,
    ),
    ("generate_needs_consent", generate_needs_consent),
    ("generate_ends_with_a_set", generate_ends_with_a_set),
    ("cancel_ends_job", cancel_ends_job),
    ("cancel_race_is_consistent", cancel_race_is_consistent),
    ("cancel_of_finished_job_is_harmless", cancel_of_finished_job),
    ("second_ai_job_is_busy", second_ai_job_is_busy),
    ("waker_runs_after_event_is_queued", waker_after_queue),
];

/// Chạy mọi phép kiểm; danh sách rỗng nghĩa là đạt.
pub fn check(factory: Factory) -> Vec<Failure> {
    let mut failures = Vec::new();
    for &(name, run) in CHECKS {
        let (tx, rx) = mpsc::channel();
        let factory = factory.clone();
        thread::spawn(move || {
            let mut client = Client::new(factory());
            let outcome = run(&mut client);
            let _ = tx.send((outcome, client.audit()));
        });
        let messages = match rx.recv_timeout(CHECK_LIMIT) {
            Ok((outcome, audit)) => audit.into_iter().chain(outcome.err()).collect(),
            Err(mpsc::RecvTimeoutError::Timeout) => vec!["treo quá thời hạn".to_string()],
            Err(mpsc::RecvTimeoutError::Disconnected) => vec!["panic".to_string()],
        };
        failures.extend(messages.into_iter().map(|message| Failure {
            check: name,
            message,
        }));
    }
    failures
}

type Log = Arc<Mutex<Vec<Event>>>;

fn lock(log: &Log) -> MutexGuard<'_, Vec<Event>> {
    log.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Lấy và ghi dưới cùng một khóa để thứ tự trong sổ đúng thứ tự nhận.
fn pull(app: &dyn ReadClue, log: &Log) {
    let mut log = lock(log);
    log.extend(app.drain_events());
}

fn is_end(body: &EventBody) -> bool {
    !matches!(body, EventBody::Progress(_))
}

fn end_in(log: &Log, job: JobId) -> Option<EventBody> {
    lock(log)
        .iter()
        .find(|e| e.job == job && is_end(&e.body))
        .map(|e| e.body.clone())
}

struct Client {
    subject: Box<dyn Subject>,
    app: Arc<dyn ReadClue>,
    log: Log,
    jobs: Vec<JobId>,
}

impl Client {
    fn new(subject: Box<dyn Subject>) -> Self {
        Client {
            app: subject.app(),
            subject,
            log: Log::default(),
            jobs: Vec::new(),
        }
    }

    fn submit(&mut self, cmd: Command) -> JobId {
        let job = self.app.submit(cmd);
        self.jobs.push(job);
        job
    }

    fn submit_held(&mut self, cmd: Command) -> JobId {
        let job = self.subject.submit_held(cmd);
        self.jobs.push(job);
        job
    }

    fn wait(&self, job: JobId, limit: Duration) -> Result<EventBody, String> {
        let start = Instant::now();
        loop {
            pull(&*self.app, &self.log);
            if let Some(body) = end_in(&self.log, job) {
                return Ok(body);
            }
            if start.elapsed() > limit {
                return Err(format!("{job:?} không kết thúc trong {limit:?}"));
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn run(&mut self, cmd: Command) -> Result<EventBody, String> {
        let job = self.submit(cmd);
        self.wait(job, JOB_LIMIT)
    }

    fn done(&mut self, cmd: Command) -> Result<Reply, String> {
        let name = format!("{cmd:?}");
        match self.run(cmd)? {
            EventBody::Done(reply) => Ok(reply),
            other => Err(format!("{name}: chờ Done, nhận {other:?}")),
        }
    }

    fn failed(&mut self, cmd: Command, kind: ErrorKind) -> Outcome {
        let name = format!("{cmd:?}");
        match self.run(cmd)? {
            EventBody::Failed(e) if e.kind == kind => Ok(()),
            other => Err(format!("{name}: chờ Failed({kind:?}), nhận {other:?}")),
        }
    }

    fn documents(&mut self) -> Result<Vec<DocumentSummary>, String> {
        match self.done(Command::ListDocuments)? {
            Reply::Documents(mut list) => {
                list.sort_by_key(|d| d.id);
                Ok(list)
            }
            other => Err(format!("ListDocuments trả {other:?}")),
        }
    }

    fn sets(&mut self) -> Result<Vec<SetSummary>, String> {
        match self.done(Command::ListSets)? {
            Reply::Sets(mut list) => {
                list.sort_by_key(|s| s.id);
                Ok(list)
            }
            other => Err(format!("ListSets trả {other:?}")),
        }
    }

    fn save_document(&mut self) -> Result<Document, String> {
        match self.done(save(160))? {
            Reply::Document(document) => Ok(document),
            other => Err(format!("SaveDocument trả {other:?}")),
        }
    }

    fn enter_adult_area(&mut self) -> Outcome {
        self.done(Command::EnterAdultArea {
            attested_18_plus: true,
        })?;
        Ok(())
    }

    /// Vào khu người lớn, đồng ý, lưu một bài; trả lệnh tạo câu cho bài đó.
    fn ready_to_generate(&mut self) -> Result<Command, String> {
        self.enter_adult_area()?;
        let engine = self.subject.engine();
        self.done(Command::RecordConsent {
            engine,
            notice_version: CONSENT_NOTICE_VERSION,
        })?;
        let document = self.save_document()?.id;
        Ok(Command::GenerateQuiz {
            document,
            engine,
            level: Level::NhanBiet,
        })
    }

    fn cancel_and_expect_cancelled(&mut self, job: JobId) -> Outcome {
        self.app.cancel(job);
        self.app.cancel(job);
        match self.wait(job, CANCEL_LIMIT)? {
            EventBody::Cancelled => Ok(()),
            other => Err(format!("sau cancel chờ Cancelled, nhận {other:?}")),
        }
    }

    /// Soát toàn bộ sự kiện đã nhận, kể cả sự kiện đến muộn.
    fn audit(&self) -> Vec<String> {
        thread::sleep(SETTLE);
        pull(&*self.app, &self.log);
        let log = lock(&self.log);
        let mut problems = Vec::new();
        let mut last_seq = None;
        let mut ends: HashMap<JobId, u32> = self.jobs.iter().map(|j| (*j, 0)).collect();
        for event in log.iter() {
            if last_seq.is_some_and(|last| event.seq <= last) {
                problems.push(format!("seq không tăng: {event:?} sau {last_seq:?}"));
            }
            last_seq = Some(event.seq);
            match ends.get_mut(&event.job) {
                None => problems.push(format!("sự kiện của job không được gửi: {event:?}")),
                Some(n) => {
                    if *n > 0 {
                        problems.push(format!("có sự kiện sau sự kiện kết thúc: {event:?}"));
                    }
                    *n += u32::from(is_end(&event.body));
                }
            }
        }
        for job in &self.jobs {
            if ends[job] != 1 {
                problems.push(format!(
                    "{job:?} có {} sự kiện kết thúc, phải là 1",
                    ends[job]
                ));
            }
        }
        problems
    }
}

fn require(ok: bool, message: impl Into<String>) -> Outcome {
    if ok { Ok(()) } else { Err(message.into()) }
}

fn save(words: usize) -> Command {
    Command::SaveDocument {
        title: "Bài kiểm hợp đồng".into(),
        // Mỗi chữ chỉ xuất hiện một lần, để engine kịch bản trích được căn cứ.
        text: (0..words)
            .map(|i| format!("chữ{i}."))
            .collect::<Vec<_>>()
            .join(" "),
        source: SourceKind::Paste,
    }
}

fn job_ids_increase(c: &mut Client) -> Outcome {
    for _ in 0..3 {
        c.run(Command::ListDocuments)?;
    }
    require(
        c.jobs.windows(2).all(|w| w[0] < w[1]),
        format!("JobId không tăng dần: {:?}", c.jobs),
    )
}

fn calls_do_not_block(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let start = Instant::now();
    let job = c.submit_held(cmd);
    require(start.elapsed() < CALL_LIMIT, "submit chặn")?;
    let start = Instant::now();
    pull(&*c.app, &c.log);
    require(start.elapsed() < CALL_LIMIT, "drain_events chặn")?;
    c.cancel_and_expect_cancelled(job)
}

fn documents_round_trip(c: &mut Client) -> Outcome {
    let saved = c.save_document()?;
    let id = saved.id;
    let got = c.done(Command::GetDocument { id })?;
    require(got == Reply::Document(saved), "GetDocument khác bản đã lưu")?;
    require(
        c.documents()?.iter().any(|d| d.id == id),
        "ListDocuments thiếu bài đã lưu",
    )?;
    c.done(Command::DeleteDocument { id })?;
    require(
        c.documents()?.iter().all(|d| d.id != id),
        "bài đã xóa vẫn còn trong danh sách",
    )?;
    c.failed(Command::GetDocument { id }, ErrorKind::NotFound)
}

fn failed_job_leaves_no_data(c: &mut Client) -> Outcome {
    let before = c.documents()?;
    for words in [149, 1501] {
        c.failed(
            save(words),
            ErrorKind::TextLength {
                words: words as u32,
                min: 150,
                max: 1500,
            },
        )?;
    }
    require(c.documents()? == before, "job lỗi vẫn để lại bài đọc")?;
    for words in [150, 1500] {
        c.done(save(words))?;
    }
    Ok(())
}

fn adult_area_is_required(c: &mut Client) -> Outcome {
    c.failed(Command::ListEngines, ErrorKind::AdultRequired)?;
    c.failed(
        Command::EnterAdultArea {
            attested_18_plus: false,
        },
        ErrorKind::AdultRequired,
    )?;
    c.failed(Command::ListEngines, ErrorKind::AdultRequired)?;
    c.enter_adult_area()?;
    c.done(Command::ListEngines)?;
    c.done(Command::LeaveAdultArea)?;
    c.failed(Command::ListEngines, ErrorKind::AdultRequired)
}

fn bundled_deletion(c: &mut Client) -> Outcome {
    let before = (c.documents()?, c.sets()?);
    let Some(id) = before
        .0
        .iter()
        .find(|d| d.source == SourceKind::Bundled)
        .map(|d| d.id)
    else {
        return Err("app mới mở không có bài kèm sẵn".into());
    };
    let delete = || Command::DeleteDocument { id };
    let refused = EventBody::Failed(AppError {
        kind: ErrorKind::AdultRequired,
        retryable: false,
    });

    let got = c.run(delete())?;
    require(
        got == refused,
        format!("học sinh xóa bài kèm sẵn: nhận {got:?}"),
    )?;
    c.enter_adult_area()?;
    c.done(Command::LeaveAdultArea)?;
    let got = c.run(delete())?;
    require(
        got == refused,
        format!("vừa rời khu người lớn: nhận {got:?}"),
    )?;
    require(
        (c.documents()?, c.sets()?) == before,
        "bị từ chối nhưng dữ liệu vẫn đổi",
    )?;

    c.enter_adult_area()?;
    c.done(delete())?;
    require(
        c.documents()?.iter().all(|d| d.id != id) && c.sets()?.iter().all(|s| s.document != id),
        "người lớn đã xóa mà bài hoặc bộ câu hỏi vẫn còn",
    )?;
    // Bài không tồn tại là `NotFound` ở cả hai khu.
    c.failed(delete(), ErrorKind::NotFound)?;
    c.done(Command::LeaveAdultArea)?;
    c.failed(delete(), ErrorKind::NotFound)
}

fn generate_needs_consent(c: &mut Client) -> Outcome {
    c.enter_adult_area()?;
    let document = c.save_document()?.id;
    let before = c.sets()?;
    let engine = c.subject.engine();
    c.failed(
        Command::GenerateQuiz {
            document,
            engine,
            level: Level::NhanBiet,
        },
        ErrorKind::ConsentRequired,
    )?;
    require(c.sets()? == before, "job lỗi vẫn để lại bộ câu hỏi")
}

fn generate_ends_with_a_set(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let Reply::Generated(made) = c.done(cmd)? else {
        return Err("GenerateQuiz không trả Generated".into());
    };
    require(
        c.sets()?.iter().any(|s| s.id == made.set),
        "ListSets thiếu bộ vừa tạo",
    )
}

fn cancel_ends_job(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let before = c.sets()?;
    let job = c.submit_held(cmd);
    c.cancel_and_expect_cancelled(job)?;
    require(c.sets()? == before, "job bị hủy vẫn để lại bộ câu hỏi")
}

/// Hủy ngay sau khi gửi: `Done` hay `Cancelled` đều được, dữ liệu phải khớp.
fn cancel_race_is_consistent(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let before = c.sets()?;
    let job = c.submit(cmd);
    c.app.cancel(job);
    match c.wait(job, CANCEL_LIMIT)? {
        EventBody::Cancelled => {
            thread::sleep(SETTLE);
            require(c.sets()? == before, "Cancelled nhưng vẫn lưu bộ câu hỏi")
        }
        EventBody::Done(Reply::Generated(made)) => require(
            c.sets()?.iter().any(|s| s.id == made.set),
            "Done nhưng không có bộ câu hỏi",
        ),
        other => Err(format!("chờ Done hoặc Cancelled, nhận {other:?}")),
    }
}

fn cancel_of_finished_job(c: &mut Client) -> Outcome {
    let job = c.submit(Command::ListDocuments);
    c.wait(job, JOB_LIMIT)?;
    c.app.cancel(job);
    c.app.cancel(job);
    c.app.cancel(JobId(u64::MAX));
    // Sự kiện thừa nếu có sẽ bị `audit` bắt.
    Ok(())
}

fn second_ai_job_is_busy(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let first = c.submit_held(cmd.clone());
    c.failed(cmd.clone(), ErrorKind::Busy)?;
    c.done(Command::ListDocuments)?;
    require(end_in(&c.log, first).is_none(), "job bị giữ đã tự kết thúc")?;
    c.cancel_and_expect_cancelled(first)?;
    c.done(cmd)?;
    Ok(())
}

/// Chỉ waker được lấy sự kiện; gọi waker trước khi xếp hàng sẽ mất sự kiện.
fn waker_after_queue(c: &mut Client) -> Outcome {
    let cmd = c.ready_to_generate()?;
    let woken = Log::default();
    let sink = woken.clone();
    let app = Arc::downgrade(&c.app);
    c.app.set_waker(Arc::new(move || {
        if let Some(app) = app.upgrade() {
            pull(&*app, &sink);
        }
    }));

    let quick = c.submit(Command::ListDocuments);
    let outcome = await_waker(&woken, quick, JOB_LIMIT).and_then(|()| {
        let held = c.submit_held(cmd);
        c.app.cancel(held);
        await_waker(&woken, held, CANCEL_LIMIT)
    });
    c.app.set_waker(Arc::new(|| {}));
    lock(&c.log).extend(lock(&woken).drain(..));
    outcome
}

fn await_waker(woken: &Log, job: JobId, limit: Duration) -> Outcome {
    let start = Instant::now();
    while end_in(woken, job).is_none() {
        require(
            start.elapsed() < limit,
            format!("waker không đưa được sự kiện kết thúc của {job:?}"),
        )?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
