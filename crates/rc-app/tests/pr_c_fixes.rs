//! Test giao diện cho PR C (cuộn tới căn cứ trên màn rộng & hẹp, giữ nút Hủy khi
//! gửi lệnh khác lúc đang tạo câu hỏi, nút Thử lại lặp đúng lệnh và không giữ khóa API).

use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_contract::*;

/// Backend giả có kiểm soát chính xác cho test cuộn căn cứ (bài đọc dài, căn cứ ở cuối).
struct LongDocBackend {
    doc: Document,
    set_id: SetId,
    q_id: QuestionId,
    opt_a: OptionId,
    evidence: Span,
    events: Mutex<Vec<Event>>,
    next_job: Mutex<u64>,
    seq: Mutex<u64>,
}

impl LongDocBackend {
    fn new() -> Self {
        let mut text = String::new();
        for i in 1..=35 {
            text.push_str(&format!(
                "Đoạn {i}: Khu phố cũ nằm cạnh một hồ nước nhỏ yên bình với hàng cây bàng rợp bóng mát mỗi buổi sáng.\n\n"
            ));
        }
        let quote = "Chi tiết căn cứ nằm ở cuối bài: cây bàng cổ thụ được trồng từ năm 1965.";
        let start = text.len() as u32;
        text.push_str(quote);
        let end = text.len() as u32;

        let doc_id = DocumentId(Uuid::from_u128(100));
        let set_id = SetId(Uuid::from_u128(200));
        let q_id = QuestionId(Uuid::from_u128(300));
        let opt_a = OptionId(Uuid::from_u128(400));

        Self {
            doc: Document {
                id: doc_id,
                title: "Bài đọc dài kiểm cuộn căn cứ".to_owned(),
                text,
                source: SourceKind::Bundled,
            },
            set_id,
            q_id,
            opt_a,
            evidence: Span { start, end },
            events: Mutex::new(Vec::new()),
            next_job: Mutex::new(0),
            seq: Mutex::new(0),
        }
    }

    fn push(&self, job: JobId, body: EventBody) {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        self.events.lock().unwrap().push(Event {
            job,
            seq: *seq,
            body,
        });
    }
}

impl ReadClue for LongDocBackend {
    fn submit(&self, cmd: Command) -> JobId {
        let mut nj = self.next_job.lock().unwrap();
        *nj += 1;
        let job = JobId(*nj);
        drop(nj);

        match cmd {
            Command::ListSets => {
                self.push(
                    job,
                    EventBody::Done(Reply::Sets(vec![SetSummary {
                        id: self.set_id,
                        document: self.doc.id,
                        title: self.doc.title.clone(),
                        origin: SetOrigin::Bundled,
                        questions: 1,
                        approved: 1,
                        ai_generated: true,
                    }])),
                );
            }
            Command::StartPractice { .. } => {
                self.push(
                    job,
                    EventBody::Done(Reply::Session(SessionView {
                        id: SessionId(Uuid::from_u128(500)),
                        kind: SessionKind::Practice,
                        questions: vec![QuestionView {
                            id: self.q_id,
                            document: self.doc.id,
                            stem: "Cây bàng cổ thụ được trồng từ năm nào?".to_owned(),
                            options: vec![
                                OptionView {
                                    id: self.opt_a,
                                    text: "Năm 1965".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(401)),
                                    text: "Năm 1980".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(402)),
                                    text: "Năm 1995".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(403)),
                                    text: "Năm 2005".to_owned(),
                                },
                            ],
                            level: Level::NhanBiet,
                            origin: SetOrigin::Bundled,
                            ai_generated: true,
                        }],
                    })),
                );
            }
            Command::GetDocument { .. } => {
                self.push(job, EventBody::Done(Reply::Document(self.doc.clone())));
            }
            Command::SubmitAnswer { .. } => {
                self.push(
                    job,
                    EventBody::Done(Reply::Answer(AnswerResult {
                        correct: true,
                        correct_option: self.opt_a,
                        explanation: "Căn cứ nằm ở dòng cuối cùng của bài đọc.".to_owned(),
                        evidence: vec![self.evidence],
                        level_after: Level::NhanBiet,
                        next_review: None,
                    })),
                );
            }
            _ => {
                self.push(job, EventBody::Done(Reply::Unit));
            }
        }
        job
    }

    fn cancel(&self, _job: JobId) {}

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn set_waker(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

fn assert_scrolls_to_evidence(size: egui::Vec2) {
    let backend = Arc::new(LongDocBackend::new());
    let mut harness = Harness::builder().with_size(size).build_ui_state(
        |ui, app: &mut ReadClueApp| app.render_ui(ui),
        ReadClueApp::new(backend),
    );
    harness.run();

    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run_steps(4);

    let before_y = harness.state().practice.last_passage_scroll_y;
    assert!(
        before_y < 10.0,
        "trước khi trả lời bài đọc phải ở đầu (offset={before_y})"
    );

    harness.get_by_label_contains("A. Năm 1965").focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    harness.get_by_label("Trả lời").focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run_steps(5);

    assert!(
        harness.query_by_label_contains("Chính xác!").is_some(),
        "phải trả lời được câu hỏi trước khi kiểm cuộn căn cứ trên màn {size:?}"
    );
    let after_y = harness.state().practice.last_passage_scroll_y;
    assert!(
        after_y > 100.0,
        "sau khi trả lời trên màn {size:?}, bài đọc phải cuộn xuống đoạn căn cứ ở cuối (before={before_y}, after={after_y})"
    );
}

#[test]
fn evidence_scrolls_into_view_on_wide_screen_after_answer() {
    assert_scrolls_to_evidence(egui::vec2(1080.0, 720.0));
}

#[test]
fn evidence_scrolls_into_view_on_narrow_screen_after_answer() {
    assert_scrolls_to_evidence(egui::vec2(520.0, 740.0));
}

/// Backend giả giữ `GenerateQuiz` ở trạng thái đang chạy trong khi lệnh khác hoàn tất ngay.
#[derive(Default)]
struct ConcurrentJobsBackend {
    next_job: Mutex<u64>,
    seq: Mutex<u64>,
    events: Mutex<Vec<Event>>,
    generate_job: Mutex<Option<JobId>>,
    cancelled: Mutex<Vec<JobId>>,
}

impl ReadClue for ConcurrentJobsBackend {
    fn submit(&self, cmd: Command) -> JobId {
        let mut nj = self.next_job.lock().unwrap();
        *nj += 1;
        let job = JobId(*nj);
        drop(nj);

        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let s = *seq;
        drop(seq);

        match cmd {
            Command::GenerateQuiz { .. } => {
                *self.generate_job.lock().unwrap() = Some(job);
                self.events.lock().unwrap().push(Event {
                    job,
                    seq: s,
                    body: EventBody::Progress(Progress::Stage(Stage::Generating { round: 1 })),
                });
            }
            Command::ListSets => {
                self.events.lock().unwrap().push(Event {
                    job,
                    seq: s,
                    body: EventBody::Done(Reply::Sets(Vec::new())),
                });
            }
            _ => {
                self.events.lock().unwrap().push(Event {
                    job,
                    seq: s,
                    body: EventBody::Done(Reply::Unit),
                });
            }
        }
        job
    }

    fn cancel(&self, job: JobId) {
        self.cancelled.lock().unwrap().push(job);
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let s = *seq;
        drop(seq);
        self.events.lock().unwrap().push(Event {
            job,
            seq: s,
            body: EventBody::Cancelled,
        });
    }

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn set_waker(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn cancel_button_stays_visible_when_other_command_runs_during_generate_quiz() {
    let backend = Arc::new(ConcurrentJobsBackend::default());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(backend.clone()),
        );
    harness.run();

    // Bắt đầu tạo câu hỏi (không kết thúc ngay)
    harness.state_mut().send(Command::GenerateQuiz {
        document: DocumentId(Uuid::from_u128(1)),
        engine: EngineId::ClaudeCode,
        level: Level::NhanBiet,
    });
    harness.run();

    let gen_job = backend
        .generate_job
        .lock()
        .unwrap()
        .expect("GenerateQuiz phải được gửi");
    assert!(
        harness.query_by_label("Hủy").is_some(),
        "phải có nút Hủy khi đang tạo câu hỏi"
    );

    // Gửi thêm một lệnh khác và để lệnh đó hoàn tất ngay
    harness.state_mut().send(Command::ListSets);
    harness.run_steps(3);

    // Nút Hủy của lượt tạo câu hỏi KHÔNG được biến mất
    assert!(
        harness.query_by_label("Hủy").is_some(),
        "khi lệnh khác chạy xong, nút Hủy của GenerateQuiz vẫn phải còn"
    );

    // Bấm Hủy phải hủy đúng job của GenerateQuiz
    harness.get_by_label("Hủy").click();
    harness.run();
    assert_eq!(*backend.cancelled.lock().unwrap(), vec![gen_job]);
}

/// Backend giả ghi lại mọi lệnh được gửi và cho phép giả lập lỗi retryable cho một lệnh chỉ định.
struct RetrySpyBackend {
    next_job: Mutex<u64>,
    seq: Mutex<u64>,
    events: Mutex<Vec<Event>>,
    submitted: Mutex<Vec<String>>,
    fail_once_analytics: Mutex<bool>,
    fail_once_api_key: Mutex<bool>,
}

impl RetrySpyBackend {
    fn new(fail_analytics: bool, fail_api_key: bool) -> Self {
        Self {
            next_job: Mutex::new(0),
            seq: Mutex::new(0),
            events: Mutex::new(Vec::new()),
            submitted: Mutex::new(Vec::new()),
            fail_once_analytics: Mutex::new(fail_analytics),
            fail_once_api_key: Mutex::new(fail_api_key),
        }
    }

    fn commands(&self) -> Vec<String> {
        self.submitted.lock().unwrap().clone()
    }
}

impl ReadClue for RetrySpyBackend {
    fn submit(&self, cmd: Command) -> JobId {
        let mut nj = self.next_job.lock().unwrap();
        *nj += 1;
        let job = JobId(*nj);
        drop(nj);

        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let s = *seq;
        drop(seq);

        let name = match &cmd {
            Command::ListSets => "ListSets",
            Command::GetAnalytics => "GetAnalytics",
            Command::SetApiKey { .. } => "SetApiKey",
            _ => "Other",
        };
        self.submitted.lock().unwrap().push(name.to_owned());

        let body = match cmd {
            Command::ListSets => EventBody::Done(Reply::Sets(Vec::new())),
            Command::GetAnalytics => {
                let mut f = self.fail_once_analytics.lock().unwrap();
                if *f {
                    *f = false;
                    EventBody::Failed(AppError {
                        kind: ErrorKind::Offline,
                        retryable: true,
                    })
                } else {
                    EventBody::Done(Reply::Analytics(Analytics {
                        answered: 0,
                        by_level: Vec::new(),
                        by_kind: Vec::new(),
                        due_reviews: 0,
                    }))
                }
            }
            Command::SetApiKey { .. } => {
                let mut f = self.fail_once_api_key.lock().unwrap();
                if *f {
                    *f = false;
                    EventBody::Failed(AppError {
                        kind: ErrorKind::TimedOut,
                        retryable: true,
                    })
                } else {
                    EventBody::Done(Reply::Unit)
                }
            }
            _ => EventBody::Done(Reply::Unit),
        };

        self.events
            .lock()
            .unwrap()
            .push(Event { job, seq: s, body });
        job
    }

    fn cancel(&self, _job: JobId) {}

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn set_waker(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn retry_button_replays_exact_failed_command_not_list_sets() {
    let backend = Arc::new(RetrySpyBackend::new(true, false));
    let mut app = ReadClueApp::new(backend.clone());
    app.active_tab = Tab::Review;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    // Lần mở đầu gửi ListSets + GetAnalytics; GetAnalytics bị lỗi retryable
    let before = backend.commands();
    assert_eq!(before.iter().filter(|c| *c == "ListSets").count(), 1);
    assert_eq!(before.iter().filter(|c| *c == "GetAnalytics").count(), 1);
    assert!(harness.query_by_label("Thử lại").is_some());

    harness.get_by_label("Thử lại").click();
    harness.run();

    let after = backend.commands();
    assert_eq!(
        after.iter().filter(|c| *c == "ListSets").count(),
        1,
        "bấm Thử lại không được gửi lại ListSets khi lệnh lỗi là GetAnalytics: {after:?}"
    );
    assert_eq!(
        after.iter().filter(|c| *c == "GetAnalytics").count(),
        2,
        "bấm Thử lại phải lặp đúng lệnh GetAnalytics vừa lỗi: {after:?}"
    );
}

#[test]
fn retry_button_does_not_retain_or_replay_api_key() {
    let backend = Arc::new(RetrySpyBackend::new(false, true));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(backend.clone()),
        );
    harness.run();

    harness.state_mut().send(Command::SetApiKey {
        engine: EngineId::ApiKeyAnthropic,
        key: SecretString::from("test-key-do-not-retain".to_owned()),
    });
    harness.run();

    assert!(
        harness.query_by_label("Thử lại").is_none(),
        "lỗi khi lưu khóa API không được hiện nút Thử lại vì không được giữ lại khóa API trong bộ nhớ"
    );
    assert_eq!(
        backend
            .commands()
            .iter()
            .filter(|c| *c == "SetApiKey")
            .count(),
        1
    );
}
