//! Khu người lớn: xác nhận tuổi, kết nối AI, đồng ý gửi bài, tạo, duyệt và xuất bộ câu hỏi (task 5.5).

use std::path::PathBuf;

use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use rc_contract::{
    Command, Decision, DocumentId, DocumentSummary, EngineId, EngineState, EngineStatus, Generated,
    Level, OutboundPreview, QuestionId, ReviewItem, ReviewSet, ReviewStatus, SecretString, SetId,
    SetSummary,
};

use crate::strings::{
    AI_GENERATED_LABEL, CODEX_MEASURED_VERSION, cli_install_guide, consent_notice,
    drop_reason_label, engine_label, engine_provider_name, engine_state_label, kind_label,
    level_label, review_status_label, set_origin_label,
};

use crate::theme::{
    ACCENT, BG_PAPER, BORDER_SUBTLE, CARD_RADIUS, ERR_TEXT, INNER_RADIUS, OK_BG, OK_TEXT,
    TEXT_MUTED, TEXT_PRIMARY, WARN_BG, WARN_TEXT, bold_font, paint_left_spine, section_rule,
};
pub use rc_contract::CONSENT_NOTICE_VERSION;

pub enum AdultAction {
    None,
    Send(Command),
}

pub struct AdultState {
    pub in_area: bool,
    pub attested_18_plus: bool,
    pub engines: Vec<EngineStatus>,
    pub selected_engine: EngineId,
    pub api_key_input: String,
    pub documents: Vec<DocumentSummary>,
    pub selected_document_idx: usize,
    pub selected_level: Level,
    pub outbound_preview: Option<OutboundPreview>,
    pub preview_for: Option<(DocumentId, EngineId)>,
    pub consent_checked: bool,
    pub confirm_sign_out: bool,
    pub confirm_delete_api_key: bool,
    pub last_generated: Option<Generated>,
    pub sets: Vec<SetSummary>,
    pub review_set: Option<ReviewSet>,
    pub editing_item: Option<QuestionId>,
    pub edit_stem: String,
    pub edit_explanation: String,
    pub export_path: String,
    pub import_set_path: String,
    pub notice: Option<String>,
    pub initialized: bool,
}

impl Default for AdultState {
    fn default() -> Self {
        Self {
            in_area: false,
            attested_18_plus: false,
            engines: Vec::new(),
            selected_engine: EngineId::ClaudeCode,
            api_key_input: String::new(),
            documents: Vec::new(),
            selected_document_idx: 0,
            selected_level: Level::NhanBiet,
            outbound_preview: None,
            preview_for: None,
            consent_checked: false,
            confirm_sign_out: false,
            confirm_delete_api_key: false,
            last_generated: None,
            sets: Vec::new(),
            review_set: None,
            editing_item: None,
            edit_stem: String::new(),
            edit_explanation: String::new(),
            export_path: crate::default_export_path("bo-cau-hoi.readclue"),
            import_set_path: String::new(),
            notice: None,
            initialized: false,
        }
    }
}

impl AdultState {
    pub fn on_entered(&mut self) {
        self.in_area = true;
        self.initialized = true;
        self.notice = Some("Đã mở khu người lớn".to_owned());
    }

    pub fn on_left(&mut self) {
        self.in_area = false;
        self.attested_18_plus = false;
        self.reset_consent_preview();
        self.confirm_sign_out = false;
        self.confirm_delete_api_key = false;
        self.review_set = None;
        self.editing_item = None;
        self.api_key_input.clear();
    }

    pub fn reset_consent_preview(&mut self) {
        self.outbound_preview = None;
        self.preview_for = None;
        self.consent_checked = false;
    }

    pub fn on_engines_loaded(&mut self, engines: Vec<EngineStatus>) {
        if !engines.iter().any(|e| e.id == self.selected_engine)
            && let Some(first) = engines.first()
        {
            self.selected_engine = first.id;
        }
        self.engines = engines;
    }

    pub fn on_documents_loaded(&mut self, docs: Vec<DocumentSummary>) {
        self.documents = docs;
        if self.selected_document_idx >= self.documents.len() {
            self.selected_document_idx = 0;
        }
    }

    pub fn on_sets_loaded(&mut self, sets: Vec<SetSummary>) {
        self.sets = sets;
    }

    pub fn on_outbound_preview(
        &mut self,
        document: DocumentId,
        engine: EngineId,
        preview: OutboundPreview,
    ) {
        self.outbound_preview = Some(preview);
        self.preview_for = Some((document, engine));
    }

    /// Chốt chặn cứng (#4): chưa xem trước đúng `(bài đọc, engine)` hiện tại thì chưa đồng ý được.
    pub fn can_record_consent(&self) -> bool {
        let Some(doc) = self.documents.get(self.selected_document_idx) else {
            return false;
        };
        self.outbound_preview.is_some() && self.preview_for == Some((doc.id, self.selected_engine))
    }

    pub fn on_generated(&mut self, generated: Generated) {
        self.last_generated = Some(generated);
        self.notice = Some("Đã tạo bộ câu hỏi nháp. Vui lòng duyệt trước khi xuất.".to_owned());
    }

    pub fn on_review_set_loaded(&mut self, set: ReviewSet) {
        self.review_set = Some(set);
        self.editing_item = None;
    }

    pub fn on_exported(&mut self, path: PathBuf, bytes: u64) {
        self.notice = Some(format!(
            "Đã xuất bộ câu hỏi tới {} ({bytes} byte)",
            path.display()
        ));
    }

    pub fn on_set_imported(&mut self, summary: SetSummary) {
        if summary.origin == rc_contract::SetOrigin::AiDraft {
            self.notice = Some(
                "Bộ này đang chờ duyệt. Nhập file không thay đổi trạng thái duyệt.".to_owned(),
            );
        } else {
            self.notice = Some(format!("Đã nhập bộ câu hỏi: {}", summary.title));
        }
    }

    fn selected_engine_status(&self) -> Option<&EngineStatus> {
        self.engines.iter().find(|e| e.id == self.selected_engine)
    }

    /// Chốt chặn cứng: chưa đồng ý hoặc chưa sẵn sàng thì tuyệt đối không tạo lệnh `GenerateQuiz`.
    pub fn try_build_generate_cmd(&self) -> Option<Command> {
        let engine = self.selected_engine_status()?;
        if !self.in_area || engine.state != EngineState::Ready || !engine.consented {
            return None;
        }
        let doc = self.documents.get(self.selected_document_idx)?;
        Some(Command::GenerateQuiz {
            document: doc.id,
            engine: engine.id,
            level: self.selected_level,
        })
    }

    /// Đếm số câu còn `Pending` trong bộ đang duyệt.
    pub fn pending_count(&self) -> usize {
        self.review_set
            .as_ref()
            .map(|s| {
                s.questions
                    .iter()
                    .filter(|q| q.status == ReviewStatus::Pending)
                    .count()
            })
            .unwrap_or(0)
    }

    /// Chốt chặn cứng: còn câu chờ duyệt (hoặc không có câu đã duyệt) thì không xuất được.
    pub fn try_build_export_cmd(&self) -> Option<Command> {
        let set = self.review_set.as_ref()?;
        let pending = set
            .questions
            .iter()
            .filter(|q| q.status == ReviewStatus::Pending)
            .count();
        let approved = set
            .questions
            .iter()
            .filter(|q| q.status == ReviewStatus::Approved)
            .count();
        let path = self.export_path.trim();
        if !self.in_area || pending > 0 || approved == 0 || path.is_empty() {
            return None;
        }
        Some(Command::ExportSet {
            id: set.summary.id,
            path: PathBuf::from(path),
        })
    }

    pub fn show(&mut self, ui: &mut Ui) -> AdultAction {
        let mut action = AdultAction::None;

        ScrollArea::vertical()
            .id_salt("rc_adult_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.in_area {
                    self.show_gate(ui, &mut action);
                    return;
                }

                ui.horizontal_wrapped(|ui| {
                    ui.heading("Khu người lớn");
                    if ui.button("Rời khu người lớn").clicked() {
                        action = AdultAction::Send(Command::LeaveAdultArea);
                    }
                    if ui.button("Làm mới").clicked() {
                        action = AdultAction::Send(Command::ListEngines);
                    }
                });
                ui.add_space(8.0);

                if let Some(msg) = &self.notice {
                    egui::Frame::NONE
                        .fill(OK_BG)
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(msg).color(OK_TEXT));
                        });
                    ui.add_space(12.0);
                }

                self.show_engines_card(ui, &mut action);
                ui.add_space(12.0);
                self.show_generate_card(ui, &mut action);
                ui.add_space(12.0);
                self.show_sets_and_review_card(ui, &mut action);
            });

        action
    }

    fn show_gate(&mut self, ui: &mut Ui, action: &mut AdultAction) {
        spine_card(ui, ACCENT, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("Khu dành cho người lớn");
            ui.add_space(8.0);
            ui.label(
                "Khu này dùng để kết nối công cụ AI, xác nhận đồng ý gửi bài, duyệt câu hỏi và xuất tệp .readclue.",
            );
            ui.add_space(8.0);
            ui.checkbox(
                &mut self.attested_18_plus,
                "Tôi xác nhận từ 18 tuổi trở lên",
            );
            ui.add_space(8.0);
            if ui
                .add_enabled(
                    self.attested_18_plus,
                    egui::Button::new(RichText::new("Vào khu người lớn").color(Color32::WHITE))
                        .fill(ACCENT),
                )
                .clicked()
            {
                *action = AdultAction::Send(Command::EnterAdultArea {
                    attested_18_plus: true,
                });
            }
        });
    }

    fn show_engines_card(&mut self, ui: &mut Ui, action: &mut AdultAction) {
        spine_card(ui, ACCENT, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("1. Kết nối công cụ AI")
                    .font(bold_font(17.0))
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(3.0);
            section_rule(ui);
            ui.add_space(6.0);

            if self.engines.is_empty() {
                ui.label(RichText::new("Đang tải danh sách công cụ AI…").color(TEXT_MUTED));
                return;
            }

            let prev_engine = self.selected_engine;
            ui.horizontal_wrapped(|ui| {
                for engine in &self.engines {
                    ui.selectable_value(
                        &mut self.selected_engine,
                        engine.id,
                        engine_label(engine.id),
                    );
                }
            });
            if self.selected_engine != prev_engine {
                self.reset_consent_preview();
                self.confirm_sign_out = false;
                self.confirm_delete_api_key = false;
            }
            ui.add_space(8.0);

            if let Some(status) = self.selected_engine_status().cloned() {
                let state_text = engine_state_label(status.state);
                let consent_text = if status.consented {
                    "Đã đồng ý gửi bài"
                } else {
                    "Chưa đồng ý gửi bài"
                };
                ui.label(format!("Trạng thái: {state_text} · {consent_text}"));
                if let Some(cli) = &status.cli {
                    let ver = cli.version.as_deref().unwrap_or("không đọc được phiên bản");
                    ui.label(
                        RichText::new(format!("Tệp CLI: {} ({ver})", cli.path.display()))
                            .small()
                            .color(TEXT_MUTED),
                    );
                }
                if status.state == EngineState::NotInstalled
                    && let Some(guide) = cli_install_guide(status.id)
                {
                    ui.add_space(4.0);
                    ui.label(RichText::new(guide).color(WARN_TEXT));
                } else if status.state == EngineState::CliTooOld
                    && status.id == EngineId::ClaudeCode
                {
                    let [major, minor, patch] = rc_contract::CLAUDE_MIN_VERSION;
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Cần Claude Code bản {major}.{minor}.{patch} trở lên. Chạy `claude update` trong Terminal rồi bấm \"Làm mới\"."
                        ))
                        .color(WARN_TEXT),
                    );
                } else if status.state == EngineState::CliUnmeasured && status.id == EngineId::Codex
                {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Codex chỉ dùng đúng bản đã kiểm {CODEX_MEASURED_VERSION}"
                        ))
                        .color(WARN_TEXT),
                    );
                }
                ui.add_space(8.0);

                let can_cli_sign_out = matches!(
                    status.state,
                    EngineState::Ready | EngineState::CliTooOld | EngineState::CliUnmeasured
                );

                ui.horizontal_wrapped(|ui| match status.id {
                    EngineId::ApiKeyAnthropic => {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.api_key_input)
                                .password(true)
                                .desired_width(240.0)
                                .hint_text("Khóa API Anthropic"),
                        );
                        let can_save = !self.api_key_input.trim().is_empty();
                        if ui
                            .add_enabled(can_save, egui::Button::new("Lưu khóa"))
                            .clicked()
                        {
                            let key = self.api_key_input.trim().to_owned();
                            self.api_key_input.clear();
                            *action = AdultAction::Send(Command::SetApiKey {
                                engine: status.id,
                                key: SecretString::from(key),
                            });
                        }
                        if !self.confirm_delete_api_key && ui.button("Xóa khóa").clicked() {
                            self.confirm_delete_api_key = true;
                        }
                    }
                    _ => {
                        if status.state == EngineState::SignedOut
                            && ui.button("Đăng nhập").clicked()
                        {
                            *action = AdultAction::Send(Command::SignIn { engine: status.id });
                        }
                        if can_cli_sign_out
                            && !self.confirm_sign_out
                            && ui.button("Đăng xuất").clicked()
                        {
                            self.confirm_sign_out = true;
                        }
                    }
                });

                if status.id == EngineId::ApiKeyAnthropic && self.confirm_delete_api_key {
                    ui.add_space(8.0);
                    egui::Frame::NONE
                        .fill(WARN_BG)
                        .stroke(Stroke::new(1.0, WARN_TEXT))
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(
                                    "Xóa khóa API Anthropic khỏi kho khóa trên máy? Bạn có thể nhập lại khóa khác bất cứ lúc nào.",
                                )
                                .color(WARN_TEXT),
                            );
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Xác nhận xóa khóa")
                                                .color(Color32::WHITE),
                                        )
                                        .fill(ERR_TEXT),
                                    )
                                    .clicked()
                                {
                                    self.confirm_delete_api_key = false;
                                    *action = AdultAction::Send(Command::SignOut {
                                        engine: status.id,
                                    });
                                }
                                if ui.button("Hủy").clicked() {
                                    self.confirm_delete_api_key = false;
                                }
                            });
                        });
                }

                if self.confirm_sign_out && can_cli_sign_out {
                    ui.add_space(8.0);
                    egui::Frame::NONE
                        .fill(WARN_BG)
                        .stroke(Stroke::new(1.0, WARN_TEXT))
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "Đăng xuất {} sẽ đăng xuất tài khoản trên cả máy (không chỉ trong VietReadClue). Bạn chắc chắn muốn tiếp tục?",
                                    engine_label(status.id)
                                ))
                                .color(WARN_TEXT),
                            );
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Xác nhận đăng xuất")
                                                .color(Color32::WHITE),
                                        )
                                        .fill(ERR_TEXT),
                                    )
                                    .clicked()
                                {
                                    self.confirm_sign_out = false;
                                    *action =
                                        AdultAction::Send(Command::SignOut { engine: status.id });
                                }
                                if ui.button("Hủy").clicked() {
                                    self.confirm_sign_out = false;
                                }
                            });
                        });
                }
            }
        });
    }

    fn show_generate_card(&mut self, ui: &mut Ui, action: &mut AdultAction) {
        spine_card(ui, ACCENT, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("2. Đồng ý gửi bài & Tạo câu hỏi")
                    .font(bold_font(17.0))
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(3.0);
            section_rule(ui);
            ui.add_space(6.0);

            if self.documents.is_empty() {
                ui.label(
                    RichText::new("Chưa có bài đọc nào. Hãy lưu bài đọc ở mục Nhập bài trước.")
                        .color(TEXT_MUTED),
                );
                return;
            }

            // Chọn bài đọc (#10: đổi bài thì đặt lại ô đồng ý và bản xem trước)
            let prev_doc_idx = self.selected_document_idx;
            egui::Grid::new("adult_gen_selectors")
                .num_columns(2)
                .min_col_width(68.0)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.add_space(ui.spacing().button_padding.y * 2.0);
                        ui.add(
                            egui::Label::new(RichText::new("Bài đọc:").size(14.0))
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (idx, doc) in self.documents.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_document_idx, idx, &doc.title);
                        }
                    });
                    ui.end_row();

                    ui.vertical(|ui| {
                        ui.add_space(ui.spacing().button_padding.y * 2.0);
                        ui.add(
                            egui::Label::new(RichText::new("Mức độ:").size(14.0))
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        for level in [Level::NhanBiet, Level::ThongHieu, Level::VanDung] {
                            ui.selectable_value(
                                &mut self.selected_level,
                                level,
                                level_label(level),
                            );
                        }
                    });
                    ui.end_row();
                });
            if self.selected_document_idx != prev_doc_idx {
                self.reset_consent_preview();
            }
            ui.add_space(8.0);

            // Xem trước nội dung gửi
            let doc_id = self.documents.get(self.selected_document_idx).map(|d| d.id);
            if let Some(doc_id) = doc_id
                && ui.button("Xem trước nội dung gửi").clicked()
            {
                *action = AdultAction::Send(Command::PreviewOutbound {
                    document: doc_id,
                    engine: self.selected_engine,
                });
            }

            if let Some(preview) = &self.outbound_preview {
                ui.add_space(6.0);
                let prev_resp = egui::Frame::NONE
                    .fill(WARN_BG)
                    .corner_radius(INNER_RADIUS)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 12,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!(
                                "Nội dung sẽ gửi tới {} (đã che {} mục, toàn bộ {} ký tự):",
                                preview.provider,
                                preview.masked,
                                preview.text.chars().count()
                            ))
                            .font(bold_font(14.0))
                            .color(WARN_TEXT),
                        );
                        ui.add_space(4.0);
                        ScrollArea::vertical()
                            .id_salt("rc_outbound_preview_scroll")
                            .max_height(190.0)
                            .show(ui, |ui| {
                                ui.label(&preview.text);
                            });
                    });
                paint_left_spine(ui, prev_resp.response.rect, WARN_TEXT);
            }

            ui.add_space(8.0);
            let consented = self
                .selected_engine_status()
                .map(|e| e.consented)
                .unwrap_or(false);

            if !consented {
                let provider = engine_provider_name(self.selected_engine);
                ui.label(
                    RichText::new("Cần xác nhận đồng ý trước khi tạo câu hỏi").color(WARN_TEXT),
                );
                ui.label(consent_notice(self.selected_engine));
                let preview_ready = self.can_record_consent();
                if !preview_ready {
                    ui.label(
                        RichText::new(
                            "Hãy bấm \"Xem trước nội dung gửi\" để kiểm tra toàn bộ văn bản trước khi đồng ý",
                        )
                        .color(TEXT_MUTED),
                    );
                }
                ui.add_enabled(
                    preview_ready,
                    egui::Checkbox::new(
                        &mut self.consent_checked,
                        format!("Tôi đồng ý gửi văn bản này tới {provider}"),
                    ),
                );
                if ui
                    .add_enabled(
                        preview_ready && self.consent_checked,
                        egui::Button::new("Ghi nhận đồng ý"),
                    )
                    .clicked()
                {
                    *action = AdultAction::Send(Command::RecordConsent {
                        engine: self.selected_engine,
                        notice_version: CONSENT_NOTICE_VERSION,
                    });
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Đã xác nhận đồng ý gửi bài").color(OK_TEXT));
                    if ui.button("Thu hồi đồng ý").clicked() {
                        self.consent_checked = false;
                        *action = AdultAction::Send(Command::RevokeConsent {
                            engine: self.selected_engine,
                        });
                    }
                });
            }

            ui.add_space(8.0);
            let can_generate = self.try_build_generate_cmd().is_some();
            if ui
                .add_enabled(
                    can_generate,
                    egui::Button::new(RichText::new("Tạo câu hỏi").color(Color32::WHITE))
                        .fill(ACCENT),
                )
                .clicked()
                && let Some(cmd) = self.try_build_generate_cmd()
            {
                *action = AdultAction::Send(cmd);
            }

            if let Some(generated) = &self.last_generated {
                ui.add_space(8.0);
                let dropped_text: Vec<String> = generated
                    .dropped
                    .iter()
                    .map(|(reason, count)| format!("{} ({count})", drop_reason_label(*reason)))
                    .collect();
                let summary = if dropped_text.is_empty() {
                    format!("Đã giữ {} câu hỏi", generated.kept)
                } else {
                    format!(
                        "Đã giữ {} câu hỏi; đã loại: {}",
                        generated.kept,
                        dropped_text.join(", ")
                    )
                };
                ui.label(RichText::new(summary).color(TEXT_MUTED));
            }
        });
    }

    fn show_sets_and_review_card(&mut self, ui: &mut Ui, action: &mut AdultAction) {
        spine_card(ui, ACCENT, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("3. Duyệt & xuất bộ câu hỏi")
                    .font(bold_font(17.0))
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(3.0);
            section_rule(ui);
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.import_set_path)
                        .desired_width(260.0)
                        .hint_text("Đường dẫn tệp .readclue"),
                );
                if ui
                    .add_enabled(
                        !self.import_set_path.trim().is_empty(),
                        egui::Button::new("Nhập tệp .readclue"),
                    )
                    .clicked()
                {
                    *action = AdultAction::Send(Command::ImportSet {
                        path: PathBuf::from(self.import_set_path.trim()),
                    });
                }
            });
            ui.add_space(8.0);

            // Chọn bộ để mở duyệt (ưu tiên bộ nháp AI lên đầu để dễ thấy)
            let mut ordered: Vec<&SetSummary> = self.sets.iter().collect();
            ordered.sort_by_key(|s| match s.origin {
                rc_contract::SetOrigin::AiDraft => 0,
                rc_contract::SetOrigin::AdultApproved => 1,
                rc_contract::SetOrigin::Bundled => 2,
            });

            let mut open_set: Option<SetId> = None;
            for set in ordered {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&set.title).font(bold_font(14.5)));
                    let ai_tag =
                        if set.ai_generated && set.origin != rc_contract::SetOrigin::AiDraft {
                            format!(" · {AI_GENERATED_LABEL}")
                        } else {
                            String::new()
                        };
                    ui.label(
                        RichText::new(format!(
                            "· {}{ai_tag} · {}/{} đã duyệt",
                            set_origin_label(set.origin),
                            set.approved,
                            set.questions
                        ))
                        .color(TEXT_MUTED),
                    );
                    if ui.button("Mở duyệt").clicked() {
                        open_set = Some(set.id);
                    }
                });
                ui.add_space(4.0);
            }
            if let Some(id) = open_set {
                *action = AdultAction::Send(Command::GetSetForReview { id });
            }

            if let Some(review_set) = self.review_set.clone() {
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                let ai_tag = if review_set.summary.ai_generated
                    && review_set.summary.origin != rc_contract::SetOrigin::AiDraft
                {
                    format!(" ({AI_GENERATED_LABEL})")
                } else {
                    String::new()
                };
                ui.label(
                    RichText::new(format!("Đang duyệt: {}{ai_tag}", review_set.summary.title))
                        .font(bold_font(15.5)),
                );

                let pending = self.pending_count();
                if pending > 0 {
                    ui.label(
                        RichText::new(format!(
                            "Còn {pending} câu chờ duyệt — hãy duyệt hoặc bỏ hết trước khi xuất"
                        ))
                        .color(WARN_TEXT),
                    );
                } else {
                    ui.label(RichText::new("Tất cả câu hỏi đã được duyệt xong").color(OK_TEXT));
                }

                ui.add_space(8.0);
                for item in &review_set.questions {
                    self.show_review_item(ui, item, action);
                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.export_path)
                            .desired_width(280.0)
                            .hint_text("bo-cau-hoi.readclue"),
                    );
                    let can_export = self.try_build_export_cmd().is_some();
                    if ui
                        .add_enabled(
                            can_export,
                            egui::Button::new(
                                RichText::new("Xuất file .readclue").color(Color32::WHITE),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                        && let Some(cmd) = self.try_build_export_cmd()
                    {
                        *action = AdultAction::Send(cmd);
                    }
                });
            }
        });
    }

    fn show_review_item(&mut self, ui: &mut Ui, item: &ReviewItem, action: &mut AdultAction) {
        egui::Frame::NONE
            .fill(BG_PAPER)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(INNER_RADIUS)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let status_color = match item.status {
                        ReviewStatus::Pending => WARN_TEXT,
                        ReviewStatus::Approved => OK_TEXT,
                        ReviewStatus::Rejected => ERR_TEXT,
                    };
                    ui.label(
                        RichText::new(review_status_label(item.status))
                            .font(bold_font(13.5))
                            .color(status_color),
                    );
                    ui.label(
                        RichText::new(format!(
                            "· {} · {}",
                            level_label(item.content.level),
                            kind_label(item.content.kind)
                        ))
                        .color(TEXT_MUTED),
                    );
                });

                if self.editing_item == Some(item.id) {
                    ui.label("Sửa câu hỏi:");
                    ui.add(egui::TextEdit::multiline(&mut self.edit_stem).desired_rows(2));
                    ui.label("Sửa giải thích:");
                    ui.add(egui::TextEdit::multiline(&mut self.edit_explanation).desired_rows(2));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Lưu sửa").clicked() {
                            let mut content = item.content.clone();
                            content.stem = self.edit_stem.clone();
                            content.explanation = self.edit_explanation.clone();
                            self.editing_item = None;
                            *action = AdultAction::Send(Command::ReviewQuestion {
                                id: item.id,
                                decision: Decision::Edit(content),
                            });
                        }
                        if ui.button("Hủy sửa").clicked() {
                            self.editing_item = None;
                        }
                    });
                } else {
                    ui.label(RichText::new(&item.content.stem).font(bold_font(14.5)));
                    for (idx, opt) in item.content.options.iter().enumerate() {
                        let letter = (b'A' + idx as u8) as char;
                        let mark = if opt.id == item.content.correct {
                            " [Đúng]"
                        } else {
                            ""
                        };
                        ui.label(format!("{letter}. {}{mark}", opt.text));
                    }
                    ui.label(
                        RichText::new(format!("Giải thích: {}", item.content.explanation))
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if item.status != ReviewStatus::Approved && ui.button("Duyệt").clicked() {
                            *action = AdultAction::Send(Command::ReviewQuestion {
                                id: item.id,
                                decision: Decision::Approve,
                            });
                        }
                        if item.status != ReviewStatus::Rejected && ui.button("Bỏ").clicked() {
                            *action = AdultAction::Send(Command::ReviewQuestion {
                                id: item.id,
                                decision: Decision::Reject,
                            });
                        }
                        if ui.button("Sửa").clicked() {
                            self.editing_item = Some(item.id);
                            self.edit_stem = item.content.stem.clone();
                            self.edit_explanation = item.content.explanation.clone();
                        }
                    });
                }
            });
    }
}

fn spine_card(ui: &mut Ui, spine_color: Color32, add_contents: impl FnOnce(&mut Ui)) {
    let resp = egui::Frame::NONE
        .fill(BG_PAPER)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CARD_RADIUS)
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(10),
        })
        .inner_margin(egui::Margin {
            left: 20,
            right: 16,
            top: 12,
            bottom: 12,
        })
        .show(ui, add_contents);
    paint_left_spine(ui, resp.response.rect, spine_color);
}
