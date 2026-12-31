//! Màn nhập văn bản (dán chữ, PDF/ảnh), sửa bản nháp và quản lý kho bài đọc (task 5.4).

use std::path::PathBuf;

use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use rc_contract::{
    Command, Document, DocumentId, DocumentSummary, Draft, DraftWarning, SetOrigin, SetSummary,
    SourceKind,
};

use crate::strings::draft_warning_label;
use crate::theme::{
    ACCENT, BG_CARD, BORDER_SUBTLE, ERR_TEXT, OK_BG, OK_TEXT, TEXT_MUTED, WARN_BG, WARN_TEXT,
    bold_font,
};

pub enum ImportAction {
    None,
    Send(Command),
}

pub struct ImportState {
    pub title: String,
    pub text: String,
    pub source: SourceKind,
    pub file_path: String,
    pub import_set_path: String,
    pub warnings: Vec<DraftWarning>,
    pub notice: Option<String>,
    pub documents: Vec<DocumentSummary>,
    pub confirm_delete: Option<DocumentId>,
    pub loaded_docs: bool,
    pub busy: bool,
    pub checking_draft: bool,
}

impl Default for ImportState {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            source: SourceKind::Paste,
            file_path: String::new(),
            import_set_path: String::new(),
            warnings: Vec::new(),
            notice: None,
            documents: Vec::new(),
            confirm_delete: None,
            loaded_docs: false,
            busy: false,
            checking_draft: false,
        }
    }
}

impl ImportState {
    pub fn on_draft_loaded(&mut self, draft: Draft) {
        let keep_ocr_warning =
            self.checking_draft && self.warnings.contains(&DraftWarning::OcrNeedsCheck);
        let keep_file_source =
            self.checking_draft && matches!(self.source, SourceKind::Image | SourceKind::Pdf);

        self.title = draft.title;
        self.text = draft.text;
        if !keep_file_source {
            self.source = draft.source;
        }
        self.warnings = draft.warnings;
        if keep_ocr_warning && !self.warnings.contains(&DraftWarning::OcrNeedsCheck) {
            self.warnings.push(DraftWarning::OcrNeedsCheck);
        }
        self.notice = Some(format!("Đã nạp bản nháp ({} từ).", draft.words));
        self.busy = false;
        self.checking_draft = false;
    }

    pub fn on_set_imported(&mut self, summary: SetSummary) {
        self.busy = false;
        self.checking_draft = false;
        if summary.origin == SetOrigin::AiDraft {
            self.notice = Some(
                "Bộ này đang chờ người lớn duyệt. Nhập file không thay đổi trạng thái duyệt."
                    .to_owned(),
            );
        } else {
            self.notice = Some(format!("Đã nhập bộ câu hỏi: {}.", summary.title));
        }
    }

    pub fn on_document_saved(&mut self, doc: Document) {
        self.title = doc.title;
        self.text = doc.text;
        self.source = doc.source;
        self.warnings.clear();
        self.notice = Some("Đã lưu bài đọc vào máy.".to_owned());
        self.busy = false;
    }

    pub fn on_documents_loaded(&mut self, docs: Vec<DocumentSummary>) {
        self.documents = docs;
        self.loaded_docs = true;
    }

    pub fn on_document_deleted(&mut self) {
        self.confirm_delete = None;
        self.notice = Some("Đã xóa bài đọc.".to_owned());
    }

    /// Khi xóa thất bại (vd: `AdultRequired`): đóng bước xác nhận, giữ bài trong danh sách.
    pub fn on_delete_failed(&mut self) {
        self.confirm_delete = None;
    }

    /// Khi lỗi hoặc hủy: giữ nguyên bản nháp để người dùng sửa tiếp.
    pub fn on_failed_or_cancelled(&mut self) {
        self.busy = false;
        self.checking_draft = false;
    }

    pub fn word_count(&self) -> usize {
        self.text.split_whitespace().count()
    }

    pub fn show(&mut self, ui: &mut Ui, in_adult_area: bool) -> ImportAction {
        let mut action = ImportAction::None;

        ScrollArea::vertical()
            .id_salt("rc_import_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading("Nhập bài đọc");
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Dán chữ trực tiếp hoặc nhập từ tệp PDF/ảnh, kiểm tra và sửa lại rồi lưu.",
                    )
                    .color(TEXT_MUTED),
                );
                ui.add_space(10.0);

                if let Some(msg) = &self.notice {
                    egui::Frame::NONE
                        .fill(OK_BG)
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(msg).color(OK_TEXT));
                        });
                    ui.add_space(8.0);
                }

                // Khung nhập từ tệp PDF / ảnh
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Nhập từ tệp PDF hoặc ảnh").font(bold_font(16.0)));
                    ui.label(
                        RichText::new(
                            "Kéo thả tệp PDF, ảnh hoặc .readclue vào cửa sổ này, hoặc nhập đường dẫn bên dưới.",
                        )
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.file_path)
                                .desired_width(360.0)
                                .hint_text("Đường dẫn tệp (.pdf, .png, .jpg)"),
                        );
                        let can_import_file = !self.file_path.trim().is_empty() && !self.busy;
                        if ui
                            .add_enabled(can_import_file, egui::Button::new("Nhập từ tệp"))
                            .clicked()
                        {
                            self.busy = true;
                            self.notice = None;
                            action = ImportAction::Send(Command::ImportFile {
                                path: PathBuf::from(self.file_path.trim()),
                            });
                        }
                    });
                });

                ui.add_space(12.0);

                // Khung nhập bộ câu hỏi (.readclue) dành cho cả học sinh
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Nhập bộ câu hỏi (.readclue)").font(bold_font(16.0)));
                    ui.label(
                        RichText::new(
                            "Học sinh có thể tự nhập bộ câu hỏi đã được người lớn duyệt.",
                        )
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let lbl = ui.label("Đường dẫn tệp .readclue");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import_set_path)
                                .desired_width(320.0)
                                .hint_text("Đường dẫn tệp .readclue"),
                        )
                        .labelled_by(lbl.id);
                        let can_import_set = !self.import_set_path.trim().is_empty() && !self.busy;
                        if ui
                            .add_enabled(can_import_set, egui::Button::new("Nhập bộ câu hỏi"))
                            .clicked()
                        {
                            self.busy = true;
                            self.notice = None;
                            action = ImportAction::Send(Command::ImportSet {
                                path: PathBuf::from(self.import_set_path.trim()),
                            });
                        }
                    });
                });

                ui.add_space(12.0);

                // Khung soạn / sửa bản nháp
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Bản nháp bài đọc").font(bold_font(16.0)));
                    ui.add_space(6.0);

                    if !self.warnings.is_empty() {
                        egui::Frame::NONE
                            .fill(WARN_BG)
                            .corner_radius(6)
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for w in &self.warnings {
                                    ui.label(
                                        RichText::new(format!("• {}", draft_warning_label(w)))
                                            .color(WARN_TEXT),
                                    );
                                }
                            });
                        ui.add_space(6.0);
                    }

                    ui.label("Tiêu đề bài đọc:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.title)
                            .desired_width(f32::INFINITY)
                            .hint_text("Ví dụ: Khu vườn trên sân thượng"),
                    );
                    ui.add_space(6.0);

                    ui.label("Nội dung văn bản:");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .desired_width(f32::INFINITY)
                            .desired_rows(10)
                            .hint_text("Dán nội dung bài đọc tiếng Việt vào đây…"),
                    );
                    ui.add_space(8.0);

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{} từ", self.word_count())).color(TEXT_MUTED),
                        );
                        ui.separator();
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("Kiểm tra bản nháp"))
                            .clicked()
                        {
                            self.busy = true;
                            self.notice = None;
                            action = ImportAction::Send(Command::ImportText {
                                title: self.title.clone(),
                                text: self.text.clone(),
                            });
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new("Lưu bài đọc").color(Color32::WHITE),
                                )
                                .fill(ACCENT),
                            )
                            .clicked()
                        {
                            self.busy = true;
                            self.notice = None;
                            action = ImportAction::Send(Command::SaveDocument {
                                title: self.title.clone(),
                                text: self.text.clone(),
                                source: self.source,
                            });
                        }
                    });
                });

                ui.add_space(12.0);

                // Kho bài đọc đã lưu
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Bài đọc đã lưu").font(bold_font(16.0)));
                        if ui.button("Tải lại").clicked() {
                            action = ImportAction::Send(Command::ListDocuments);
                        }
                    });
                    ui.add_space(6.0);

                    if self.documents.is_empty() {
                        ui.label(RichText::new("Chưa có bài đọc nào được lưu.").color(TEXT_MUTED));
                    } else {
                        for doc in &self.documents {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&doc.title).font(bold_font(14.5)));
                                ui.label(
                                    RichText::new(format!(
                                        "({} từ · {} bộ câu hỏi)",
                                        doc.words, doc.sets
                                    ))
                                    .color(TEXT_MUTED),
                                );
                                let can_delete = doc.source != SourceKind::Bundled || in_adult_area;
                                if can_delete && self.confirm_delete == Some(doc.id) {
                                    if doc.source == SourceKind::Bundled {
                                        ui.label(
                                            RichText::new(
                                                "Bài kèm sẵn sẽ không tự hồi lại. Bài làm của bài này cũng bị xóa.",
                                            )
                                            .color(WARN_TEXT),
                                        );
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Xác nhận xóa").color(Color32::WHITE),
                                            )
                                            .fill(ERR_TEXT),
                                        )
                                        .clicked()
                                    {
                                        action = ImportAction::Send(Command::DeleteDocument {
                                            id: doc.id,
                                        });
                                    }
                                    if ui.button("Hủy").clicked() {
                                        self.confirm_delete = None;
                                    }
                                } else if can_delete
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Xóa").color(ERR_TEXT),
                                            )
                                            .stroke(Stroke::new(1.0, ERR_TEXT)),
                                        )
                                        .clicked()
                                {
                                    self.confirm_delete = Some(doc.id);
                                }
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
            });

        action
    }
}

fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(14))
}
