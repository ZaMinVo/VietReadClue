//! Khung ứng dụng `ReadClueApp`: điều hướng tab, hàng đợi lệnh, báo lỗi tiếng Việt.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, RichText, Ui};
use rc_contract::{AppError, Command, EventBody, JobId, QuestionId, ReadClue, Reply};

use crate::practice::{PracticeAction, PracticeState};
use crate::strings::{error_message, progress_label};
use crate::theme::{
    ACCENT, BG_HEADER, BORDER_SUBTLE, ERR_BG, ERR_TEXT, TEXT_MUTED, TEXT_PRIMARY, WARN_BG,
    WARN_TEXT, apply_theme, bold_font,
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
    ListSets,
    StartPractice,
    GetDocument,
    SubmitAnswer(QuestionId),
    ReportQuestion(QuestionId),
}

pub struct ReadClueApp {
    backend: Arc<dyn ReadClue>,
    pub active_tab: Tab,
    pub practice: PracticeState,
    in_flight: HashMap<JobId, JobKind>,
    active_progress: Option<(JobId, String)>,
    last_error: Option<AppError>,
    initialized: bool,
    theme_applied: bool,
}

impl ReadClueApp {
    pub fn new(backend: Arc<dyn ReadClue>) -> Self {
        Self {
            backend,
            active_tab: Tab::Practice,
            practice: PracticeState::default(),
            in_flight: HashMap::new(),
            active_progress: None,
            last_error: None,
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
            Command::GetDocument { .. } => JobKind::GetDocument,
            Command::SubmitAnswer { question, .. } => JobKind::SubmitAnswer(*question),
            Command::ReportQuestion { id, .. } => JobKind::ReportQuestion(*id),
            _ => return,
        };
        let job = self.backend.submit(cmd);
        self.in_flight.insert(job, kind);
        self.active_progress = Some((job, "Đang xử lý…".to_owned()));
        self.last_error = None;
    }

    fn poll_events(&mut self) {
        let events = self.backend.drain_events();
        for ev in events {
            match ev.body {
                EventBody::Progress(p) => {
                    self.active_progress = Some((ev.job, progress_label(&p)));
                }
                EventBody::Done(reply) => {
                    let kind = self.in_flight.remove(&ev.job);
                    if self.active_progress.as_ref().map(|(j, _)| *j) == Some(ev.job) {
                        self.active_progress = None;
                    }
                    self.handle_reply(kind, reply);
                }
                EventBody::Failed(err) => {
                    let kind = self.in_flight.remove(&ev.job);
                    if self.active_progress.as_ref().map(|(j, _)| *j) == Some(ev.job) {
                        self.active_progress = None;
                    }
                    if matches!(kind, Some(JobKind::ListSets)) {
                        self.practice.loading_sets = false;
                    }
                    if matches!(kind, Some(JobKind::SubmitAnswer(_))) {
                        self.practice.submitting_answer = false;
                    }
                    self.last_error = Some(err);
                }
                EventBody::Cancelled => {
                    let kind = self.in_flight.remove(&ev.job);
                    if self.active_progress.as_ref().map(|(j, _)| *j) == Some(ev.job) {
                        self.active_progress = None;
                    }
                    if matches!(kind, Some(JobKind::ListSets)) {
                        self.practice.loading_sets = false;
                    }
                    if matches!(kind, Some(JobKind::SubmitAnswer(_))) {
                        self.practice.submitting_answer = false;
                    }
                }
            }
        }
    }

    fn handle_reply(&mut self, kind: Option<JobKind>, reply: Reply) {
        match (kind, reply) {
            (Some(JobKind::ListSets), Reply::Sets(sets)) => {
                self.practice.on_sets_loaded(sets);
            }
            (Some(JobKind::StartPractice), Reply::Session(session)) => {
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
            _ => {}
        }
    }

    pub fn render_ui(&mut self, ui: &mut Ui) {
        if !self.theme_applied {
            apply_theme(ui.ctx());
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

        egui::Panel::top("rc_header")
            .frame(
                egui::Frame::NONE
                    .fill(BG_HEADER)
                    .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("ReadClue")
                            .font(bold_font(20.0))
                            .color(ACCENT),
                    );
                    ui.separator();
                    ui.selectable_value(&mut self.active_tab, Tab::Practice, "Đọc & Làm bài");
                    ui.selectable_value(&mut self.active_tab, Tab::Review, "Ôn tập & Tiến độ");
                    ui.selectable_value(&mut self.active_tab, Tab::Import, "Nhập bài");
                    ui.selectable_value(&mut self.active_tab, Tab::Adult, "Khu người lớn");
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            // Dải tiến độ / đang tải
            if let Some((job, label)) = self.active_progress.clone() {
                egui::Frame::NONE
                    .fill(WARN_BG)
                    .corner_radius(6)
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
                    .corner_radius(6)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&text.title).font(bold_font(15.0)).color(ERR_TEXT));
                        ui.label(RichText::new(&text.next_step).color(TEXT_PRIMARY));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if err.retryable
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Thử lại").color(Color32::WHITE),
                                        )
                                        .fill(ACCENT),
                                    )
                                    .clicked()
                            {
                                self.last_error = None;
                                self.send(Command::ListSets);
                            }
                            if ui.button("Đóng").clicked() {
                                self.last_error = None;
                            }
                        });
                    });
                ui.add_space(10.0);
            }

            match self.active_tab {
                Tab::Practice => {
                    if let PracticeAction::Send(cmd) = self.practice.show(ui) {
                        self.send(cmd);
                    }
                }
                Tab::Review => show_placeholder(
                    ui,
                    "Ôn tập & Tiến độ",
                    "Mục ôn câu sai, thống kê và xuất dữ liệu sẽ có ở task 5.3.",
                ),
                Tab::Import => show_placeholder(
                    ui,
                    "Nhập bài",
                    "Mục dán văn bản, nhập PDF/ảnh và sửa bản nháp sẽ có ở task 5.4.",
                ),
                Tab::Adult => show_placeholder(
                    ui,
                    "Khu người lớn",
                    "Mục kết nối AI, xác nhận đồng ý, tạo câu hỏi, duyệt và xuất file sẽ có ở task 5.5.",
                ),
            }
        });
    }
}

fn show_placeholder(ui: &mut Ui, title: &str, description: &str) {
    ui.heading(title);
    ui.add_space(6.0);
    ui.label(RichText::new(description).color(TEXT_MUTED));
}

impl eframe::App for ReadClueApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}
