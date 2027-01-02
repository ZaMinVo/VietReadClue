//! Khung ứng dụng `ReadClueApp`: điều hướng tab, hàng đợi lệnh, báo lỗi tiếng Việt.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, RichText, Ui};
use rc_contract::{
    AppError, Command, DocumentId, EngineId, EventBody, JobId, QuestionId, ReadClue, Reply, SetId,
};

use crate::adult::{AdultAction, AdultState};
use crate::import::{ImportAction, ImportState};
use crate::practice::{PracticeAction, PracticeState};
use crate::progress::{ProgressAction, ProgressState};
use crate::strings::{error_message, progress_label};
use crate::theme::{
    ACCENT, BG_HEADER, BG_PAGE, BORDER_SUBTLE, ERR_BG, ERR_TEXT, INNER_RADIUS, LOGO_ASPECT_RATIO,
    LOGO_HEIGHT_PX, TEXT_PRIMARY, WARN_BG, WARN_TEXT, apply_theme, bold_font, load_logo_texture,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Practice,
    Review,
    Import,
    Adult,
}

#[derive(Debug, Clone)]
enum JobKind {
    // Thực hành
    ListSets,
    StartPractice,
    StartReview,
    GetDocument,
    SubmitAnswer(QuestionId),
    ReportQuestion(QuestionId),
    // Tiến độ
    GetAnalytics,
    ExportStudentData,
    DeleteStudentData,
    // Nhập bài
    ImportText,
    ImportFile,
    SaveDocument,
    ListDocuments,
    DeleteDocument,
    // Khu người lớn
    EnterAdultArea,
    LeaveAdultArea,
    ListEngines,
    SignIn,
    SignOut,
    SetApiKey,
    PreviewOutbound(DocumentId, EngineId),
    RecordConsent,
    RevokeConsent,
    GenerateQuiz,
    GetSetForReview,
    ReviewQuestion(SetId),
    ExportSet,
    ImportSet,
}

struct InFlightJob {
    kind: JobKind,
    /// Không giữ lại `Command::SetApiKey` để tránh giữ khóa bí mật trong bộ nhớ để thử lại.
    retry_cmd: Option<Command>,
}

fn clone_for_retry(cmd: &Command) -> Option<Command> {
    if matches!(cmd, Command::SetApiKey { .. }) {
        None
    } else {
        Some(cmd.clone())
    }
}

pub struct ReadClueApp {
    backend: Arc<dyn ReadClue>,
    pub active_tab: Tab,
    pub practice: PracticeState,
    pub progress: ProgressState,
    pub import: ImportState,
    pub adult: AdultState,
    in_flight: HashMap<JobId, InFlightJob>,
    active_jobs: Vec<(JobId, String)>,
    last_error: Option<AppError>,
    last_failed_cmd: Option<Command>,
    logo_texture: Option<egui::TextureHandle>,
    initialized: bool,
    theme_applied: bool,
}

impl ReadClueApp {
    pub fn new(backend: Arc<dyn ReadClue>) -> Self {
        Self {
            backend,
            active_tab: Tab::Practice,
            practice: PracticeState::default(),
            progress: ProgressState::default(),
            import: ImportState::default(),
            adult: AdultState::default(),
            in_flight: HashMap::new(),
            active_jobs: Vec::new(),
            last_error: None,
            last_failed_cmd: None,
            logo_texture: None,
            initialized: false,
            theme_applied: false,
        }
    }

    pub fn send(&mut self, cmd: Command) {
        let kind = match &cmd {
            Command::ListSets => {
                self.practice.loading_sets = true;
                JobKind::ListSets
            }
            Command::StartPractice { .. } => JobKind::StartPractice,
            Command::StartReview => JobKind::StartReview,
            Command::GetDocument { .. } => JobKind::GetDocument,
            Command::SubmitAnswer { question, .. } => {
                self.practice.submitting_answer = true;
                JobKind::SubmitAnswer(*question)
            }
            Command::ReportQuestion { id, .. } => JobKind::ReportQuestion(*id),
            Command::GetAnalytics => {
                self.progress.loading = true;
                JobKind::GetAnalytics
            }
            Command::ExportStudentData { .. } => JobKind::ExportStudentData,
            Command::DeleteStudentData => JobKind::DeleteStudentData,
            Command::ImportText { .. } => {
                self.import.busy = true;
                self.import.checking_draft = true;
                JobKind::ImportText
            }
            Command::ImportFile { .. } => {
                self.import.busy = true;
                self.import.checking_draft = false;
                JobKind::ImportFile
            }
            Command::SaveDocument { .. } => {
                self.import.busy = true;
                JobKind::SaveDocument
            }
            Command::ListDocuments => JobKind::ListDocuments,
            Command::DeleteDocument { .. } => JobKind::DeleteDocument,
            Command::EnterAdultArea { .. } => JobKind::EnterAdultArea,
            Command::LeaveAdultArea => JobKind::LeaveAdultArea,
            Command::ListEngines => JobKind::ListEngines,
            Command::SignIn { .. } => JobKind::SignIn,
            Command::SignOut { .. } => JobKind::SignOut,
            Command::SetApiKey { .. } => JobKind::SetApiKey,
            Command::PreviewOutbound { document, engine } => {
                JobKind::PreviewOutbound(*document, *engine)
            }
            Command::RecordConsent { .. } => JobKind::RecordConsent,
            Command::RevokeConsent { .. } => JobKind::RevokeConsent,
            Command::GenerateQuiz { .. } => JobKind::GenerateQuiz,
            Command::GetSetForReview { .. } => JobKind::GetSetForReview,
            Command::ReviewQuestion { .. } => {
                let Some(set_id) = self.adult.review_set.as_ref().map(|s| s.summary.id) else {
                    return;
                };
                JobKind::ReviewQuestion(set_id)
            }
            Command::ExportSet { .. } => JobKind::ExportSet,
            Command::ImportSet { .. } => {
                self.import.busy = true;
                JobKind::ImportSet
            }
            _ => return,
        };
        let retry_cmd = clone_for_retry(&cmd);
        let job = self.backend.submit(cmd);
        self.in_flight.insert(job, InFlightJob { kind, retry_cmd });
        self.active_jobs.push((job, "Đang xử lý…".to_owned()));
        self.last_error = None;
        self.last_failed_cmd = None;
    }

    fn poll_events(&mut self) {
        let events = self.backend.drain_events();
        for ev in events {
            match ev.body {
                EventBody::Progress(p) => {
                    let label = progress_label(&p);
                    if let Some((_, existing)) =
                        self.active_jobs.iter_mut().find(|(j, _)| *j == ev.job)
                    {
                        *existing = label;
                    } else {
                        self.active_jobs.push((ev.job, label));
                    }
                }
                EventBody::Done(reply) => {
                    let info = self.in_flight.remove(&ev.job);
                    self.active_jobs.retain(|(j, _)| *j != ev.job);
                    self.handle_reply(info.map(|i| i.kind), reply);
                }
                EventBody::Failed(err) => {
                    let info = self.in_flight.remove(&ev.job);
                    self.active_jobs.retain(|(j, _)| *j != ev.job);
                    let (kind, retry_cmd) = match info {
                        Some(i) => (Some(i.kind), i.retry_cmd),
                        None => (None, None),
                    };
                    let refresh_engines = matches!(kind, Some(JobKind::GenerateQuiz))
                        && err.kind == rc_contract::ErrorKind::NotSignedIn
                        && self.adult.in_area;
                    self.handle_failed_or_cancelled(kind);
                    if refresh_engines {
                        self.send(Command::ListEngines);
                    }
                    self.last_failed_cmd = if err.retryable { retry_cmd } else { None };
                    self.last_error = Some(err);
                }
                EventBody::Cancelled => {
                    let info = self.in_flight.remove(&ev.job);
                    self.active_jobs.retain(|(j, _)| *j != ev.job);
                    self.handle_failed_or_cancelled(info.map(|i| i.kind));
                }
            }
        }
    }

    fn handle_failed_or_cancelled(&mut self, kind: Option<JobKind>) {
        match kind {
            Some(JobKind::ListSets) => self.practice.loading_sets = false,
            Some(JobKind::SubmitAnswer(_)) => self.practice.submitting_answer = false,
            Some(JobKind::GetAnalytics) => self.progress.loading = false,
            Some(
                JobKind::ImportText
                | JobKind::ImportFile
                | JobKind::SaveDocument
                | JobKind::ImportSet,
            ) => {
                self.import.on_failed_or_cancelled();
            }
            Some(JobKind::DeleteDocument) => {
                self.import.on_delete_failed();
            }
            _ => {}
        }
    }

    fn handle_reply(&mut self, kind: Option<JobKind>, reply: Reply) {
        match (kind, reply) {
            (Some(JobKind::ListSets), Reply::Sets(sets)) => {
                self.practice.on_sets_loaded(sets.clone());
                self.adult.on_sets_loaded(sets);
            }
            (Some(JobKind::StartPractice | JobKind::StartReview), Reply::Session(session)) => {
                self.active_tab = Tab::Practice;
                if let Some(cmd) = self.practice.on_session_started(session) {
                    self.send(cmd);
                }
            }
            (Some(JobKind::GetDocument), Reply::Document(doc)) => {
                self.practice.on_document_loaded(doc);
            }
            (Some(JobKind::SubmitAnswer(question_id)), Reply::Answer(result)) => {
                self.practice.on_answer_received(question_id, result);
            }
            (Some(JobKind::ReportQuestion(question_id)), Reply::Unit) => {
                self.practice.on_report_saved(question_id);
            }
            (Some(JobKind::GetAnalytics), Reply::Analytics(analytics)) => {
                self.progress.on_analytics_loaded(analytics);
            }
            (Some(JobKind::ExportStudentData), Reply::Exported { path, bytes }) => {
                self.progress.on_exported(path, bytes);
            }
            (Some(JobKind::DeleteStudentData), Reply::Unit) => {
                self.progress.on_deleted();
                self.send(Command::GetAnalytics);
            }
            (Some(JobKind::ImportText | JobKind::ImportFile), Reply::Draft(draft)) => {
                self.import.on_draft_loaded(draft);
            }
            (Some(JobKind::SaveDocument), Reply::Document(doc)) => {
                self.import.on_document_saved(doc);
                self.send(Command::ListDocuments);
            }
            (Some(JobKind::ListDocuments), Reply::Documents(docs)) => {
                self.import.on_documents_loaded(docs.clone());
                self.adult.on_documents_loaded(docs);
            }
            (Some(JobKind::DeleteDocument), Reply::Unit) => {
                self.import.on_document_deleted();
                self.send(Command::ListDocuments);
                self.send(Command::ListSets);
            }
            (Some(JobKind::EnterAdultArea), Reply::Unit) => {
                self.adult.on_entered();
                self.send(Command::ListEngines);
                self.send(Command::ListDocuments);
                self.send(Command::ListSets);
            }
            (Some(JobKind::LeaveAdultArea), Reply::Unit) => {
                self.adult.on_left();
                self.import.confirm_delete = None;
                self.send(Command::ListSets);
            }
            (Some(JobKind::ListEngines), Reply::Engines(engines)) => {
                self.adult.on_engines_loaded(engines);
            }
            (
                Some(
                    JobKind::SignIn
                    | JobKind::SignOut
                    | JobKind::SetApiKey
                    | JobKind::RecordConsent
                    | JobKind::RevokeConsent,
                ),
                Reply::Unit,
            ) => {
                self.send(Command::ListEngines);
            }
            (Some(JobKind::PreviewOutbound(doc, engine)), Reply::Outbound(preview)) => {
                self.adult.on_outbound_preview(doc, engine, preview);
            }
            (Some(JobKind::GenerateQuiz), Reply::Generated(generated)) => {
                self.adult.on_generated(generated);
                self.send(Command::ListSets);
            }
            (Some(JobKind::GetSetForReview), Reply::SetForReview(set)) => {
                self.adult.on_review_set_loaded(set);
            }
            (Some(JobKind::ReviewQuestion(set_id)), Reply::Unit) => {
                self.send(Command::GetSetForReview { id: set_id });
                self.send(Command::ListSets);
            }
            (Some(JobKind::ExportSet), Reply::Exported { path, bytes }) => {
                self.adult.on_exported(path, bytes);
            }
            (Some(JobKind::ImportSet), Reply::SetSummary(summary)) => {
                self.adult.on_set_imported(summary.clone());
                self.import.on_set_imported(summary);
                self.send(Command::ListSets);
            }
            _ => {}
        }
    }

    fn ensure_tab_loaded(&mut self) {
        match self.active_tab {
            Tab::Review if !self.progress.loaded_once && !self.progress.loading => {
                self.progress.loaded_once = true;
                self.send(Command::GetAnalytics);
            }
            Tab::Import if !self.import.loaded_docs => {
                self.import.loaded_docs = true;
                self.send(Command::ListDocuments);
            }
            _ => {}
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        if self.active_tab != Tab::Import || self.import.busy {
            return;
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let Some(file) = dropped.first() else {
            return;
        };
        let path = file.path().to_path_buf();
        let is_readclue = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("readclue"));
        if is_readclue {
            self.import.import_set_path = path.display().to_string();
            self.import.notice = None;
            self.send(Command::ImportSet { path });
        } else if self.import.has_draft_content() {
            self.import.pending_drop = Some(path);
        } else {
            self.import.file_path = path.display().to_string();
            self.import.notice = None;
            self.send(Command::ImportFile { path });
        }
    }

    pub fn render_ui(&mut self, ui: &mut Ui) {
        if !self.theme_applied {
            apply_theme(ui.ctx());
            self.logo_texture = load_logo_texture(ui.ctx());
            let ctx = ui.ctx().clone();
            self.backend.set_waker(Arc::new(move || {
                ctx.request_repaint();
            }));
            self.theme_applied = true;
        }
        if !self.initialized {
            self.initialized = true;
            self.send(Command::ListSets);
        }

        self.poll_events();
        self.ensure_tab_loaded();
        self.handle_dropped_files(ui.ctx());

        let prev_tab = self.active_tab;
        egui::Panel::top("rc_header")
            .frame(
                egui::Frame::NONE
                    .fill(BG_HEADER)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        let size = egui::vec2(LOGO_HEIGHT_PX * LOGO_ASPECT_RATIO, LOGO_HEIGHT_PX);
                        ui.add(
                            egui::Image::from_texture((tex.id(), size))
                                .alt_text(crate::APP_DISPLAY_NAME),
                        );
                    } else {
                        ui.label(
                            RichText::new(crate::APP_DISPLAY_NAME)
                                .font(bold_font(20.0))
                                .color(ACCENT),
                        );
                    }
                    ui.separator();
                    for (tab, label) in [
                        (Tab::Practice, "Đọc & Làm bài"),
                        (Tab::Review, "Ôn tập & Tiến độ"),
                        (Tab::Import, "Nhập bài"),
                        (Tab::Adult, "Khu người lớn"),
                    ] {
                        let selected = self.active_tab == tab;
                        let resp = ui.selectable_value(&mut self.active_tab, tab, label);
                        if selected {
                            let r = resp.rect;
                            ui.painter().hline(
                                r.left()..=r.right(),
                                r.bottom() - 1.0,
                                egui::Stroke::new(2.0, ACCENT),
                            );
                        }
                    }
                });
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.left() - 20.0..=rect.right() + 20.0,
                    rect.bottom() + 8.0,
                    egui::Stroke::new(1.0, BORDER_SUBTLE),
                );
            });

        if self.active_tab != prev_tab && self.active_tab == Tab::Review {
            self.send(Command::GetAnalytics);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_PAGE)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ui, |ui| {
                // Dải tiến độ / đang tải (giữ nút Hủy riêng cho từng việc đang chạy)
                for (job, label) in self.active_jobs.clone() {
                    egui::Frame::NONE
                        .fill(WARN_BG)
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(label).color(WARN_TEXT));
                                if ui.button("Hủy").clicked() {
                                    self.backend.cancel(job);
                                }
                            });
                        });
                    ui.add_space(8.0);
                }

                // Dải báo lỗi tiếng Việt
                if let Some(err) = self.last_error.clone() {
                    let text = error_message(&err.kind);
                    egui::Frame::NONE
                        .fill(ERR_BG)
                        .stroke(egui::Stroke::new(1.0, ERR_TEXT))
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&text.title)
                                    .font(bold_font(15.0))
                                    .color(ERR_TEXT),
                            );
                            ui.label(RichText::new(&text.next_step).color(TEXT_PRIMARY));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if err.retryable
                                    && self.last_failed_cmd.is_some()
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Thử lại").color(Color32::WHITE),
                                            )
                                            .fill(ACCENT),
                                        )
                                        .clicked()
                                    && let Some(cmd) = self.last_failed_cmd.take()
                                {
                                    self.last_error = None;
                                    self.send(cmd);
                                }
                                if ui.button("Đóng").clicked() {
                                    self.last_error = None;
                                    self.last_failed_cmd = None;
                                }
                            });
                        });
                    ui.add_space(12.0);
                }

                match self.active_tab {
                    Tab::Practice => {
                        if let PracticeAction::Send(cmd) = self.practice.show(ui) {
                            self.send(cmd);
                        }
                    }
                    Tab::Review => {
                        if let ProgressAction::Send(cmd) = self.progress.show(ui) {
                            self.send(cmd);
                        }
                    }
                    Tab::Import => {
                        if let ImportAction::Send(cmd) = self.import.show(ui, self.adult.in_area) {
                            self.send(cmd);
                        }
                    }
                    Tab::Adult => {
                        if let AdultAction::Send(cmd) = self.adult.show(ui) {
                            self.send(cmd);
                        }
                    }
                }
            });
    }
}

impl eframe::App for ReadClueApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}
