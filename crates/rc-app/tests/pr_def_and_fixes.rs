//! Test đỏ trước → xanh sau cho 4 lỗi giao diện và PR D, E, F (`crates/rc-app`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_app::strings::error_message;
use rc_contract::*;
use rc_fake::Fake;

/// Backend giả linh hoạt cho các test lỗi 1–2 và PR D/E/F.
struct ScriptedBackend {
    next_job: Mutex<u64>,
    seq: Mutex<u64>,
    events: Mutex<Vec<Event>>,
    submitted: Mutex<Vec<Command>>,
    engines: Mutex<Vec<EngineStatus>>,
    sets: Mutex<Vec<SetSummary>>,
    docs: Mutex<Vec<Document>>,
    fail_once_import_file: Mutex<bool>,
    keep_second_import_pending: Mutex<bool>,
    import_attempts: Mutex<u32>,
    fail_once_submit_answer: Mutex<bool>,
    keep_second_answer_pending: Mutex<bool>,
    answer_attempts: Mutex<u32>,
    fail_generate_not_signed_in: Mutex<bool>,
}

impl Default for ScriptedBackend {
    fn default() -> Self {
        Self {
            next_job: Mutex::new(0),
            seq: Mutex::new(0),
            events: Mutex::new(Vec::new()),
            submitted: Mutex::new(Vec::new()),
            engines: Mutex::new(vec![
                EngineStatus {
                    id: EngineId::ClaudeCode,
                    state: EngineState::NotInstalled,
                    consented: false,
                    cli: None,
                },
                EngineStatus {
                    id: EngineId::Codex,
                    state: EngineState::NotInstalled,
                    consented: false,
                    cli: None,
                },
                EngineStatus {
                    id: EngineId::ApiKeyAnthropic,
                    state: EngineState::Ready,
                    consented: true,
                    cli: None,
                },
            ]),
            sets: Mutex::new(Vec::new()),
            docs: Mutex::new(Vec::new()),
            fail_once_import_file: Mutex::new(false),
            keep_second_import_pending: Mutex::new(false),
            import_attempts: Mutex::new(0),
            fail_once_submit_answer: Mutex::new(false),
            keep_second_answer_pending: Mutex::new(false),
            answer_attempts: Mutex::new(0),
            fail_generate_not_signed_in: Mutex::new(false),
        }
    }
}

impl ScriptedBackend {
    fn push(&self, job: JobId, body: EventBody) {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        self.events.lock().unwrap().push(Event {
            job,
            seq: *seq,
            body,
        });
    }

    fn count_submitted(&self, pred: impl Fn(&Command) -> bool) -> usize {
        self.submitted
            .lock()
            .unwrap()
            .iter()
            .filter(|c| pred(c))
            .count()
    }
}

impl ReadClue for ScriptedBackend {
    fn submit(&self, cmd: Command) -> JobId {
        let mut nj = self.next_job.lock().unwrap();
        *nj += 1;
        let job = JobId(*nj);
        drop(nj);

        self.submitted.lock().unwrap().push(cmd.clone());

        match cmd {
            Command::ListSets => {
                let sets = self.sets.lock().unwrap().clone();
                self.push(job, EventBody::Done(Reply::Sets(sets)));
            }
            Command::ListDocuments => {
                let docs = self
                    .docs
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|d| DocumentSummary {
                        id: d.id,
                        title: d.title.clone(),
                        words: d.text.split_whitespace().count() as u32,
                        sets: 0,
                        source: d.source,
                    })
                    .collect();
                self.push(job, EventBody::Done(Reply::Documents(docs)));
            }
            Command::GetDocument { id } => {
                let doc = self
                    .docs
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|d| d.id == id)
                    .cloned()
                    .unwrap();
                self.push(job, EventBody::Done(Reply::Document(doc)));
            }
            Command::EnterAdultArea { .. } | Command::LeaveAdultArea => {
                self.push(job, EventBody::Done(Reply::Unit));
            }
            Command::ListEngines => {
                let engines = self.engines.lock().unwrap().clone();
                self.push(job, EventBody::Done(Reply::Engines(engines)));
            }
            Command::SignOut { engine } => {
                if let Some(e) = self
                    .engines
                    .lock()
                    .unwrap()
                    .iter_mut()
                    .find(|e| e.id == engine)
                {
                    e.state = EngineState::SignedOut;
                }
                self.push(job, EventBody::Done(Reply::Unit));
            }
            Command::ImportFile { path } => {
                let mut attempts = self.import_attempts.lock().unwrap();
                *attempts += 1;
                let n = *attempts;
                drop(attempts);

                let mut fail = self.fail_once_import_file.lock().unwrap();
                if *fail {
                    *fail = false;
                    self.push(
                        job,
                        EventBody::Failed(AppError {
                            kind: ErrorKind::TimedOut,
                            retryable: true,
                        }),
                    );
                } else if n >= 2 && *self.keep_second_import_pending.lock().unwrap() {
                    self.push(job, EventBody::Progress(Progress::Stage(Stage::Reading)));
                } else {
                    self.push(
                        job,
                        EventBody::Done(Reply::Draft(Draft {
                            title: path
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            text: "Nội dung nhận dạng từ ảnh mẫu.".to_owned(),
                            words: 6,
                            source: SourceKind::Image,
                            warnings: vec![DraftWarning::OcrNeedsCheck],
                        })),
                    );
                }
            }
            Command::ImportText { title, text } => {
                let words = text.split_whitespace().count() as u32;
                self.push(
                    job,
                    EventBody::Done(Reply::Draft(Draft {
                        title,
                        text,
                        words,
                        source: SourceKind::Paste,
                        warnings: Vec::new(),
                    })),
                );
            }
            Command::ImportSet { .. } => {
                let summary = SetSummary {
                    id: SetId(Uuid::from_u128(9001)),
                    document: DocumentId(Uuid::from_u128(9002)),
                    title: "Bộ câu hỏi nhập từ tệp".to_owned(),
                    origin: SetOrigin::AdultApproved,
                    questions: 5,
                    approved: 5,
                    ai_generated: true,
                };
                self.sets.lock().unwrap().push(summary.clone());
                self.push(job, EventBody::Done(Reply::SetSummary(summary)));
            }
            Command::GenerateQuiz { .. } => {
                let mut fail = self.fail_generate_not_signed_in.lock().unwrap();
                if *fail {
                    *fail = false;
                    // Giống SystemEngines: hãng từ chối khóa -> lần ListEngines sau trả SignedOut.
                    if let Some(e) = self
                        .engines
                        .lock()
                        .unwrap()
                        .iter_mut()
                        .find(|e| e.id == EngineId::ApiKeyAnthropic)
                    {
                        e.state = EngineState::SignedOut;
                    }
                    self.push(
                        job,
                        EventBody::Failed(AppError {
                            kind: ErrorKind::NotSignedIn,
                            retryable: false,
                        }),
                    );
                } else {
                    self.push(job, EventBody::Done(Reply::Unit));
                }
            }
            Command::StartPractice { .. } => {
                let set = self.sets.lock().unwrap()[0].clone();
                let doc_id = set.document;
                self.push(
                    job,
                    EventBody::Done(Reply::Session(SessionView {
                        id: SessionId(Uuid::from_u128(700)),
                        kind: SessionKind::Practice,
                        questions: vec![QuestionView {
                            id: QuestionId(Uuid::from_u128(701)),
                            document: doc_id,
                            stem: "Câu hỏi mẫu?".to_owned(),
                            options: vec![
                                OptionView {
                                    id: OptionId(Uuid::from_u128(710)),
                                    text: "Đáp án A".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(711)),
                                    text: "Đáp án B".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(712)),
                                    text: "Đáp án C".to_owned(),
                                },
                                OptionView {
                                    id: OptionId(Uuid::from_u128(713)),
                                    text: "Đáp án D".to_owned(),
                                },
                            ],
                            level: Level::NhanBiet,
                            origin: set.origin,
                            ai_generated: set.ai_generated,
                        }],
                    })),
                );
            }
            Command::SubmitAnswer { .. } => {
                let mut attempts = self.answer_attempts.lock().unwrap();
                *attempts += 1;
                let n = *attempts;
                drop(attempts);

                let mut fail = self.fail_once_submit_answer.lock().unwrap();
                if *fail {
                    *fail = false;
                    self.push(
                        job,
                        EventBody::Failed(AppError {
                            kind: ErrorKind::TimedOut,
                            retryable: true,
                        }),
                    );
                } else if n >= 2 && *self.keep_second_answer_pending.lock().unwrap() {
                    self.push(job, EventBody::Progress(Progress::Stage(Stage::Saving)));
                } else {
                    self.push(
                        job,
                        EventBody::Done(Reply::Answer(AnswerResult {
                            correct: true,
                            correct_option: OptionId(Uuid::from_u128(710)),
                            explanation: "Giải thích.".to_owned(),
                            evidence: Vec::new(),
                            level_after: Level::NhanBiet,
                            next_review: None,
                        })),
                    );
                }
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

fn enter_adult(backend: Arc<ScriptedBackend>) -> Harness<'static, ReadClueApp> {
    let mut app = ReadClueApp::new(backend);
    app.active_tab = Tab::Adult;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1080.0, 2200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();
    harness
        .get_by_label_contains("Tôi xác nhận từ 18 tuổi")
        .click();
    harness.run();
    harness.get_by_label("Vào khu người lớn").click();
    harness.run();
    harness
}

fn sample_doc_and_set(origin: SetOrigin, ai_generated: bool) -> (Document, SetSummary) {
    let doc = Document {
        id: DocumentId(Uuid::from_u128(10)),
        title: "Bài đọc kiểm nhãn AI".to_owned(),
        text: "Nội dung bài đọc ngắn để kiểm nhãn nguồn AI.".to_owned(),
        source: SourceKind::Bundled,
    };
    let set = SetSummary {
        id: SetId(Uuid::from_u128(20)),
        document: doc.id,
        title: doc.title.clone(),
        origin,
        questions: 5,
        approved: 5,
        ai_generated,
    };
    (doc, set)
}

// ---------- Lỗi 1: "Thử lại" phải bật lại import.busy và submitting_answer ----------

#[test]
fn retry_import_file_sets_import_busy_immediately() {
    let backend = Arc::new(ScriptedBackend::default());
    *backend.fail_once_import_file.lock().unwrap() = true;
    *backend.keep_second_import_pending.lock().unwrap() = true;

    let mut app = ReadClueApp::new(backend);
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    harness.state_mut().import.file_path = "/tmp/sample.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    assert!(harness.query_by_label("Thử lại").is_some());
    assert!(!harness.state().import.busy);

    harness.get_by_label("Thử lại").click();
    harness.run();

    assert!(
        harness.state().import.busy,
        "bấm Thử lại lệnh nhập tệp phải bật lại import.busy trong lúc lệnh chạy lại"
    );
}

#[test]
fn retry_submit_answer_sets_submitting_answer_immediately() {
    let backend = Arc::new(ScriptedBackend::default());
    let (doc, set) = sample_doc_and_set(SetOrigin::Bundled, true);
    backend.docs.lock().unwrap().push(doc);
    backend.sets.lock().unwrap().push(set);
    *backend.fail_once_submit_answer.lock().unwrap() = true;
    *backend.keep_second_answer_pending.lock().unwrap() = true;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(backend),
        );
    harness.run();

    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();
    harness.get_by_label_contains("A. ").click();
    harness.run();
    harness.get_by_label("Trả lời").click();
    harness.run();

    assert!(harness.query_by_label("Thử lại").is_some());
    assert!(!harness.state().practice.submitting_answer);

    harness.get_by_label("Thử lại").click();
    harness.run();

    assert!(
        harness.state().practice.submitting_answer,
        "bấm Thử lại lệnh SubmitAnswer phải bật lại practice.submitting_answer"
    );
}

// ---------- Lỗi 2: Khóa bị từ chối phải tự cập nhật khỏi "Sẵn sàng" ----------

#[test]
fn refused_api_key_refreshes_engine_state_without_manual_refresh() {
    let backend = Arc::new(ScriptedBackend::default());
    let (doc, _set) = sample_doc_and_set(SetOrigin::Bundled, true);
    backend.docs.lock().unwrap().push(doc);
    *backend.fail_generate_not_signed_in.lock().unwrap() = true;

    let mut harness = enter_adult(backend);
    harness.get_by_label("Khóa API Anthropic").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Trạng thái: Sẵn sàng")
            .is_some(),
        "ban đầu khóa API đang Sẵn sàng"
    );

    harness.get_by_label("Tạo câu hỏi").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Trạng thái: Chưa đăng nhập")
            .is_some(),
        "khi GenerateQuiz trả NotSignedIn, giao diện phải tự cập nhật sang Chưa đăng nhập mà không cần bấm Làm mới"
    );
    assert!(
        harness
            .query_by_label_contains("Chưa đăng nhập công cụ AI")
            .is_some(),
        "vẫn phải giữ dải thông báo lỗi cho người dùng đọc"
    );
}

// ---------- Lỗi 3 & PR D: Nút xóa khóa API hiện cả khi "Chưa đăng nhập" ----------

#[test]
fn delete_api_key_button_works_with_confirmation_when_ready() {
    let backend = Arc::new(ScriptedBackend::default());
    let mut harness = enter_adult(backend.clone());
    harness.get_by_label("Khóa API Anthropic").click();
    harness.run();

    harness.get_by_label("Xóa khóa").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::ApiKeyAnthropic
            }
        )),
        0,
        "bấm Xóa khóa lần đầu chưa được gửi lệnh ngay"
    );

    harness.get_by_label("Hủy").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::ApiKeyAnthropic
            }
        )),
        0
    );

    harness.get_by_label("Xóa khóa").click();
    harness.run();
    harness.get_by_label("Xác nhận xóa khóa").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::ApiKeyAnthropic
            }
        )),
        1,
        "xác nhận xóa khóa phải gửi Command::SignOut cho ApiKeyAnthropic"
    );
}

#[test]
fn delete_api_key_button_visible_when_signed_out() {
    let backend = Arc::new(ScriptedBackend::default());
    if let Some(e) = backend
        .engines
        .lock()
        .unwrap()
        .iter_mut()
        .find(|e| e.id == EngineId::ApiKeyAnthropic)
    {
        e.state = EngineState::SignedOut;
    }

    let mut harness = enter_adult(backend.clone());
    harness.get_by_label("Khóa API Anthropic").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Trạng thái: Chưa đăng nhập")
            .is_some()
    );
    assert!(
        harness.query_by_label("Xóa khóa").is_some(),
        "nút Xóa khóa phải hiện cả khi khóa API đang ở trạng thái Chưa đăng nhập"
    );
    harness.get_by_label("Xóa khóa").click();
    harness.run();
    harness.get_by_label("Xác nhận xóa khóa").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::ApiKeyAnthropic
            }
        )),
        1
    );
}

// ---------- Lỗi 4 & PR D: CLI quá cũ / chưa kiểm có nút Đăng xuất; Codex nêu bản; hướng dẫn cài ----------

#[test]
fn cli_too_old_and_unmeasured_show_sign_out_with_confirmation() {
    let backend = Arc::new(ScriptedBackend::default());
    {
        let mut engines = backend.engines.lock().unwrap();
        engines[0].state = EngineState::CliTooOld;
        engines[0].cli = Some(CliInfo {
            path: PathBuf::from("/usr/local/bin/claude"),
            version: Some("2.0.9".to_owned()),
        });
        engines[1].state = EngineState::CliUnmeasured;
        engines[1].cli = Some(CliInfo {
            path: PathBuf::from("/usr/local/bin/codex"),
            version: Some("0.170.0".to_owned()),
        });
    }

    let mut harness = enter_adult(backend.clone());
    // Claude Code: CliTooOld
    harness.get_by_label("Claude Code").click();
    harness.run();
    assert!(
        harness.query_by_label("Đăng xuất").is_some(),
        "Claude Code quá cũ vẫn phải có nút Đăng xuất"
    );
    harness.get_by_label("Đăng xuất").click();
    harness.run();
    harness.get_by_label("Xác nhận đăng xuất").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::ClaudeCode
            }
        )),
        1
    );

    // Codex: CliUnmeasured
    harness.get_by_label("Codex").click();
    harness.run();
    assert!(
        harness.query_by_label("Đăng xuất").is_some(),
        "Codex phiên bản chưa kiểm vẫn phải có nút Đăng xuất"
    );
    harness.get_by_label("Đăng xuất").click();
    harness.run();
    harness.get_by_label("Xác nhận đăng xuất").click();
    harness.run();
    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SignOut {
                engine: EngineId::Codex
            }
        )),
        1
    );
}

#[test]
fn cli_unmeasured_error_message_mentions_codex_measured_version() {
    let msg = error_message(&ErrorKind::CliUnmeasured {
        found: "0.170.0".to_owned(),
    });
    let text = format!("{} {}", msg.title, msg.next_step);
    assert!(
        text.contains("0.180.0"),
        "thông báo CliUnmeasured phải nêu bản Codex đã kiểm (0.180.0): {text}"
    );
}

#[test]
fn cli_not_installed_shows_install_instructions() {
    let backend = Arc::new(ScriptedBackend::default());
    let mut harness = enter_adult(backend);

    harness.get_by_label("Claude Code").click();
    harness.run();
    assert!(
        harness.query_by_label_contains("Cài Claude Code").is_some(),
        "Claude Code chưa cài phải hiện hướng dẫn cài"
    );

    harness.get_by_label("Codex").click();
    harness.run();
    assert!(
        harness.query_by_label_contains("0.180.0").is_some(),
        "Codex chưa cài phải hướng dẫn cài đúng bản 0.180.0"
    );
}

// ---------- PR E: Nhãn "AI viết" ----------

#[test]
fn practice_set_list_shows_both_adult_approved_and_ai_written_labels() {
    let backend = Arc::new(ScriptedBackend::default());
    let (doc, set) = sample_doc_and_set(SetOrigin::AdultApproved, true);
    backend.docs.lock().unwrap().push(doc);
    backend.sets.lock().unwrap().push(set);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(backend),
        );
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Người lớn đã duyệt")
            .is_some()
    );
    assert!(
        harness.query_by_label_contains("AI viết").is_some(),
        "bộ AI đã duyệt phải hiện cả nhãn 'Người lớn đã duyệt' lẫn 'AI viết'"
    );
}

#[test]
fn practice_session_shows_ai_written_label_for_bundled_ai_question() {
    let backend = Arc::new(ScriptedBackend::default());
    let (doc, set) = sample_doc_and_set(SetOrigin::Bundled, true);
    backend.docs.lock().unwrap().push(doc);
    backend.sets.lock().unwrap().push(set);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(backend),
        );
    harness.run();
    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();

    assert!(harness.query_by_label_contains("Bài kèm sẵn").is_some());
    assert!(
        harness.query_by_label_contains("AI viết").is_some(),
        "câu hỏi kèm sẵn do AI viết phải hiện nhãn 'AI viết'"
    );
}

#[test]
fn adult_set_list_shows_both_adult_approved_and_ai_written_labels() {
    let backend = Arc::new(ScriptedBackend::default());
    let (doc, set) = sample_doc_and_set(SetOrigin::AdultApproved, true);
    backend.docs.lock().unwrap().push(doc);
    backend.sets.lock().unwrap().push(set);

    let harness = enter_adult(backend);
    assert!(
        harness
            .query_by_label_contains("Người lớn đã duyệt")
            .is_some()
    );
    assert!(
        harness.query_by_label_contains("AI viết").is_some(),
        "danh sách bộ ở khu người lớn phải ghi cả 'Người lớn đã duyệt' và 'AI viết'"
    );
}

// ---------- PR F: Kéo thả, học sinh nhập bộ, giữ lời nhắc OCR ----------

#[derive(Debug)]
struct TestDroppedFile(PathBuf);

impl egui::DroppedFile for TestDroppedFile {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn dropping_image_file_imports_it_on_import_tab() {
    let backend = Arc::new(ScriptedBackend::default());
    let mut app = ReadClueApp::new(backend.clone());
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    let path = PathBuf::from("/tmp/trang-sach.png");
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile(path.clone())));
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { path: p } if p == &path)),
        1,
        "kéo thả ảnh vào tab Nhập bài phải gửi Command::ImportFile"
    );
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "nạp ảnh xong phải có cảnh báo OCR"
    );
}

#[test]
fn dropping_readclue_file_imports_set_on_import_tab() {
    let backend = Arc::new(ScriptedBackend::default());
    let mut app = ReadClueApp::new(backend.clone());
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    let path = PathBuf::from("/tmp/bo-moi.readclue");
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile(path.clone())));
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportSet { path: p } if p == &path)),
        1,
        "kéo thả tệp .readclue vào tab Nhập bài phải gửi Command::ImportSet"
    );
}

#[test]
fn student_can_import_readclue_set_without_entering_adult_area() {
    let fake = Arc::new(Fake::new());
    let mut app = ReadClueApp::new(fake);
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    assert!(!harness.state().adult.in_area);
    let input = harness
        .query_by_label("Đường dẫn tệp .readclue")
        .expect("tab Nhập bài phải có ô nhập đường dẫn tệp .readclue cho học sinh");
    input.focus();
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("/tmp/chia-se.readclue".to_owned()));
    harness.run();

    harness.get_by_label("Nhập bộ câu hỏi").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Đã nhập bộ câu hỏi")
            .is_some(),
        "học sinh tự nhập tệp .readclue ngoài khu người lớn phải thấy xác nhận thành công"
    );
}

#[test]
fn checking_draft_preserves_ocr_warning_and_source() {
    let backend = Arc::new(ScriptedBackend::default());
    let mut app = ReadClueApp::new(backend);
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();

    harness.state_mut().import.file_path = "/tmp/anh-ocr.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    assert_eq!(harness.state().import.source, SourceKind::Image);
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck)
    );

    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Image,
        "Kiểm tra bản nháp không được đổi nguồn ảnh về Paste"
    );
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "Kiểm tra bản nháp phải giữ lại lời nhắc OCR"
    );
}
