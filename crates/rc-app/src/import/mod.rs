//! Màn nhập văn bản (dán chữ, PDF/ảnh), sửa bản nháp và quản lý kho bài đọc (task 5.4).

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use rc_contract::{
    Command, Document, DocumentId, DocumentSummary, Draft, DraftWarning, SetOrigin, SetSummary,
    SourceKind,
};

use crate::strings::draft_warning_label;
use crate::theme::{
    ACCENT, BG_PAPER, BORDER_SUBTLE, CARD_RADIUS, ERR_TEXT, INNER_RADIUS, OK_BG, OK_TEXT,
    TEXT_MUTED, TEXT_PRIMARY, WARN_BG, WARN_TEXT, bold_font, paint_left_spine, section_rule,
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
    pub pending_drop: Option<PathBuf>,
    file_origin_text: Option<String>,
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
            pending_drop: None,
            file_origin_text: None,
            loaded_docs: false,
            busy: false,
            checking_draft: false,
        }
    }
}

impl ImportState {
    pub fn has_draft_content(&self) -> bool {
        !self.title.trim().is_empty() || !self.text.trim().is_empty()
    }

    fn keeps_current_file_origin(&self, candidate_text: &str) -> bool {
        matches!(self.source, SourceKind::Image | SourceKind::Pdf)
            && self
                .file_origin_text
                .as_deref()
                .is_some_and(|origin| keeps_file_origin(origin, candidate_text))
    }

    pub fn effective_source(&self) -> SourceKind {
        if self.keeps_current_file_origin(&self.text) {
            self.source
        } else {
            SourceKind::Paste
        }
    }

    pub fn on_draft_loaded(&mut self, draft: Draft) {
        let same_file_origin = self.checking_draft && self.keeps_current_file_origin(&draft.text);
        let keep_ocr_warning =
            same_file_origin && self.warnings.contains(&DraftWarning::OcrNeedsCheck);

        self.title = draft.title;
        self.text = draft.text;
        if !same_file_origin {
            self.source = draft.source;
            self.file_origin_text = matches!(draft.source, SourceKind::Image | SourceKind::Pdf)
                .then(|| self.text.clone());
        }
        self.warnings = draft.warnings;
        if keep_ocr_warning && !self.warnings.contains(&DraftWarning::OcrNeedsCheck) {
            self.warnings.push(DraftWarning::OcrNeedsCheck);
        }
        self.notice = Some(format!("Đã nạp bản nháp ({} từ)", draft.words));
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
            self.notice = Some(format!("Đã nhập bộ câu hỏi: {}", summary.title));
        }
    }

    pub fn on_document_saved(&mut self, doc: Document) {
        self.title = doc.title;
        self.text = doc.text;
        self.source = doc.source;
        self.warnings.clear();
        self.file_origin_text =
            matches!(doc.source, SourceKind::Image | SourceKind::Pdf).then(|| self.text.clone());
        self.notice = Some("Đã lưu bài đọc vào máy".to_owned());
        self.busy = false;
    }

    pub fn on_documents_loaded(&mut self, docs: Vec<DocumentSummary>) {
        self.documents = docs;
        self.loaded_docs = true;
    }

    pub fn on_document_deleted(&mut self) {
        self.confirm_delete = None;
        self.notice = Some("Đã xóa bài đọc".to_owned());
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
                        "Dán chữ trực tiếp hoặc nhập từ tệp PDF/ảnh, kiểm tra và sửa lại rồi lưu",
                    )
                    .color(TEXT_MUTED),
                );
                ui.add_space(12.0);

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

                // Khung nhập từ tệp PDF / ảnh
                spine_card(ui, ACCENT, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Nhập từ tệp PDF hoặc ảnh")
                            .font(bold_font(17.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Kéo thả tệp PDF, ảnh hoặc .readclue vào cửa sổ này, hoặc nhập đường dẫn bên dưới",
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
                            let path = PathBuf::from(self.file_path.trim());
                            if self.has_draft_content() {
                                self.pending_drop = Some(path);
                            } else {
                                self.busy = true;
                                self.notice = None;
                                action = ImportAction::Send(Command::ImportFile { path });
                            }
                        }
                    });
                    if let Some(pending_path) = self.pending_drop.clone() {
                        let file_name = pending_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| pending_path.display().to_string());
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
                                        "Bản nháp đang soạn sẽ bị ghi đè bởi tệp «{file_name}». Bạn có muốn tiếp tục?"
                                    ))
                                    .color(WARN_TEXT),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(
                                            !self.busy,
                                            egui::Button::new(
                                                RichText::new("Ghi đè bản nháp")
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(ERR_TEXT),
                                        )
                                        .clicked()
                                    {
                                        self.pending_drop = None;
                                        self.file_path = pending_path.display().to_string();
                                        self.notice = None;
                                        self.busy = true;
                                        action = ImportAction::Send(Command::ImportFile {
                                            path: pending_path,
                                        });
                                    }
                                    if ui.button("Hủy").clicked() {
                                        self.pending_drop = None;
                                    }
                                });
                            });
                    }
                });

                ui.add_space(12.0);

                // Khung nhập bộ câu hỏi (.readclue) dành cho cả học sinh
                spine_card(ui, BORDER_SUBTLE, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Nhập bộ câu hỏi (.readclue)")
                            .font(bold_font(17.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Học sinh có thể tự nhập bộ câu hỏi đã được người lớn duyệt",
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
                spine_card(ui, ACCENT, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Bản nháp bài đọc")
                            .font(bold_font(17.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(8.0);

                    if !self.warnings.is_empty() {
                        egui::Frame::NONE
                            .fill(WARN_BG)
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for w in &self.warnings {
                                    ui.label(
                                        RichText::new(format!("• {}", draft_warning_label(w)))
                                            .color(WARN_TEXT),
                                    );
                                }
                            });
                        ui.add_space(8.0);
                    }

                    ui.label("Tiêu đề bài đọc:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.title)
                            .desired_width(f32::INFINITY)
                            .hint_text("Ví dụ: Khu vườn trên sân thượng"),
                    );
                    ui.add_space(8.0);

                    ui.label("Nội dung văn bản:");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .desired_width(f32::INFINITY)
                            .desired_rows(10)
                            .hint_text("Dán nội dung bài đọc"),
                    );
                    if self.text.trim().is_empty() && !self.checking_draft {
                        self.file_origin_text = None;
                    }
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
                            let source = self.effective_source();
                            self.busy = true;
                            self.notice = None;
                            action = ImportAction::Send(Command::SaveDocument {
                                title: self.title.clone(),
                                text: self.text.clone(),
                                source,
                            });
                        }
                    });
                });

                ui.add_space(12.0);

                // Kho bài đọc đã lưu
                spine_card(ui, BORDER_SUBTLE, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Bài đọc đã lưu")
                                .font(bold_font(17.0))
                                .color(TEXT_PRIMARY),
                        );
                        if ui.button("Tải lại").clicked() {
                            action = ImportAction::Send(Command::ListDocuments);
                        }
                    });
                    ui.add_space(8.0);

                    if self.documents.is_empty() {
                        ui.label(RichText::new("Chưa có bài đọc nào được lưu").color(TEXT_MUTED));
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
            top: 16,
            bottom: 16,
        })
        .show(ui, add_contents);
    paint_left_spine(ui, resp.response.rect, spine_color);
}

fn strip_vietnamese_diacritics(ch: char) -> Option<char> {
    match ch {
        '\u{0300}'..='\u{036f}' => None,
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ'
        | 'ẫ' | 'ậ' => Some('a'),
        'đ' => Some('d'),
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
            Some('e')
        }
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => Some('i'),
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở'
        | 'ỡ' | 'ợ' => Some('o'),
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
            Some('u')
        }
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => Some('y'),
        other => Some(other),
    }
}

fn normalized_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
                .chars()
                .filter_map(strip_vietnamese_diacritics)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Kiểm tra nội dung sau khi sửa còn là bản OCR từ tệp gốc (sửa lỗi chính tả, sửa dấu
/// hoặc cắt bớt đoạn thừa) hay đã bị thay thế bằng một văn bản dán khác.
///
/// So khớp theo từ đã bỏ dấu tiếng Việt và giữ thứ tự bằng LCS (dãy con chung dài nhất),
/// đo theo tỉ lệ từ *hiện tại* khớp đúng thứ tự trong bản gốc (`LCS / cur.len() >= 0.5`).
/// Như vậy:
/// - sửa dấu toàn bài vẫn giữ nguồn tệp và lời nhắc OCR;
/// - chỉ cắt bớt đoạn thừa vẫn giữ nguồn tệp và lời nhắc OCR;
/// - dán bài khác (dù chung nhiều từ nối tiếng Việt) sẽ bị coi là chữ dán (`Paste`).
fn keeps_file_origin(origin: &str, current: &str) -> bool {
    let cur = normalized_words(current);
    if cur.is_empty() {
        return false;
    }
    let orig = normalized_words(origin);
    if orig.is_empty() {
        return false;
    }
    if orig == cur {
        return true;
    }
    let cur_len = cur.len();
    let threshold = cur_len.div_ceil(2);

    // Ánh xạ từ sang mã số u32 để so sánh nhanh và chỉ giữ lại các từ có mặt ở cả hai phía
    // (không làm thay đổi độ dài LCS, nhưng giảm mạnh kích thước bảng với bài dài ~1500 từ).
    let mut dict: HashMap<&str, u32> = HashMap::with_capacity(orig.len());
    let mut orig_ids: Vec<u32> = Vec::with_capacity(orig.len());
    for w in &orig {
        let next_id = dict.len() as u32;
        let id = *dict.entry(w.as_str()).or_insert(next_id);
        orig_ids.push(id);
    }

    let mut seen_in_cur = vec![false; dict.len()];
    let mut cur_filtered: Vec<u32> = Vec::with_capacity(cur_len);
    for w in &cur {
        if let Some(&id) = dict.get(w.as_str()) {
            seen_in_cur[id as usize] = true;
            cur_filtered.push(id);
        }
    }
    if cur_filtered.len() < threshold {
        return false;
    }

    let orig_filtered: Vec<u32> = orig_ids
        .into_iter()
        .filter(|&id| seen_in_cur[id as usize])
        .collect();
    if orig_filtered.len() < threshold {
        return false;
    }
    if orig_filtered == cur_filtered {
        return true;
    }

    lcs_at_least(&orig_filtered, &cur_filtered, threshold)
}

/// Trả về `true` nếu độ dài LCS giữa `a` và `b` >= `threshold`.
/// Dùng 2 hàng trượt (bộ nhớ `O(min(len_a, len_b))`) và dừng sớm khi đã đạt hoặc không thể đạt.
fn lcs_at_least(a: &[u32], b: &[u32], threshold: usize) -> bool {
    if threshold == 0 {
        return true;
    }
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    if short.len() < threshold {
        return false;
    }
    let m = short.len();
    let mut prev = vec![0usize; m + 1];
    let mut curr = vec![0usize; m + 1];
    let total = long.len();

    for (i, &x) in long.iter().enumerate() {
        curr[0] = 0;
        for (j, &y) in short.iter().enumerate() {
            curr[j + 1] = if x == y {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        let best = curr[m];
        if best >= threshold {
            return true;
        }
        let remaining = total - i - 1;
        if best + remaining < threshold {
            return false;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m] >= threshold
}
