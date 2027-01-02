//! Màn danh sách bài đọc, làm bài trắc nghiệm và tô sáng căn cứ (task 5.2).

use std::collections::{HashMap, HashSet};

use egui::{Color32, RichText, ScrollArea, Stroke, TextFormat, Ui};
use rc_contract::{
    AnswerResult, Command, Document, OptionId, QuestionId, ReportReason, SessionView, SetOrigin,
    SetSummary, Span,
};

use crate::strings::{AI_GENERATED_LABEL, level_label, report_reason_label, set_origin_label};
use crate::theme::{
    ACCENT, ACCENT_SOFT, BG_CARD, BG_PAPER, BORDER_SUBTLE, CARD_RADIUS, ERR_BG, ERR_TEXT,
    EVIDENCE_BG, EVIDENCE_TEXT, EVIDENCE_UNDERLINE, INNER_RADIUS, OK_BG, OK_TEXT,
    PASSAGE_FONT_SIZE, PASSAGE_LINE_HEIGHT, RULE_SUBTLE, TAG_RADIUS, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, WARN_BG, WARN_TEXT, bold_font,
};

/// Một đoạn văn bản sau khi cắt theo các `Span` căn cứ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSegment<'a> {
    pub text: &'a str,
    pub highlighted: bool,
}

/// Trích chính xác các đoạn chữ căn cứ từ `Document::text` (chỉ nhận biên UTF-8 hợp lệ).
pub fn extract_evidence_slices<'a>(text: &'a str, spans: &[Span]) -> Vec<&'a str> {
    spans
        .iter()
        .filter_map(|span| {
            let start = span.start as usize;
            let end = span.end as usize;
            if start < end
                && end <= text.len()
                && text.is_char_boundary(start)
                && text.is_char_boundary(end)
            {
                Some(&text[start..end])
            } else {
                None
            }
        })
        .collect()
}

/// Chia văn bản thành các đoạn thường và đoạn tô sáng theo `spans`. Không bao giờ panic.
pub fn highlight_spans<'a>(text: &'a str, spans: &[Span]) -> Vec<TextSegment<'a>> {
    let mut valid: Vec<(usize, usize)> = spans
        .iter()
        .filter_map(|span| {
            let start = span.start as usize;
            let end = span.end as usize;
            if start < end
                && end <= text.len()
                && text.is_char_boundary(start)
                && text.is_char_boundary(end)
            {
                Some((start, end))
            } else {
                None
            }
        })
        .collect();

    if valid.is_empty() {
        return vec![TextSegment {
            text,
            highlighted: false,
        }];
    }

    valid.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(valid.len());
    for (s, e) in valid {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
            continue;
        }
        merged.push((s, e));
    }

    let mut segments = Vec::with_capacity(merged.len() * 2 + 1);
    let mut cursor = 0;
    for (s, e) in merged {
        if cursor < s {
            segments.push(TextSegment {
                text: &text[cursor..s],
                highlighted: false,
            });
        }
        segments.push(TextSegment {
            text: &text[s..e],
            highlighted: true,
        });
        cursor = e;
    }
    if cursor < text.len() {
        segments.push(TextSegment {
            text: &text[cursor..],
            highlighted: false,
        });
    }
    segments
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PracticeView {
    SetList,
    Session,
    Summary,
}

pub enum PracticeAction {
    None,
    Send(Command),
}

pub struct PracticeState {
    pub view: PracticeView,
    pub sets: Vec<SetSummary>,
    pub loading_sets: bool,
    pub last_set_id: Option<rc_contract::SetId>,
    pub session: Option<SessionView>,
    pub current_index: usize,
    pub document: Option<Document>,
    pub selected_option: Option<OptionId>,
    pub submitting_answer: bool,
    pub first_answers: HashMap<QuestionId, AnswerResult>,
    pub reporting: bool,
    pub report_reason: ReportReason,
    pub reported_questions: HashSet<QuestionId>,
    pub report_saved_for: Option<QuestionId>,
    pub last_level_after: Option<rc_contract::Level>,
    pending_scroll_to_evidence: Option<QuestionId>,
    pub last_passage_scroll_y: f32,
}

impl Default for PracticeState {
    fn default() -> Self {
        Self {
            view: PracticeView::SetList,
            sets: Vec::new(),
            loading_sets: false,
            last_set_id: None,
            session: None,
            current_index: 0,
            document: None,
            selected_option: None,
            submitting_answer: false,
            first_answers: HashMap::new(),
            reporting: false,
            report_reason: ReportReason::WrongAnswer,
            reported_questions: HashSet::new(),
            report_saved_for: None,
            last_level_after: None,
            pending_scroll_to_evidence: None,
            last_passage_scroll_y: 0.0,
        }
    }
}

impl PracticeState {
    pub fn on_sets_loaded(&mut self, sets: Vec<SetSummary>) {
        self.sets = sets;
        self.loading_sets = false;
    }

    pub fn on_session_started(&mut self, session: SessionView) -> Option<Command> {
        self.current_index = 0;
        self.selected_option = None;
        self.submitting_answer = false;
        self.first_answers.clear();
        self.reporting = false;
        self.report_saved_for = None;
        self.document = None;
        self.last_level_after = None;
        self.pending_scroll_to_evidence = None;
        self.last_passage_scroll_y = 0.0;
        let first_doc = session.questions.first().map(|q| q.document);
        self.session = Some(session);
        self.view = PracticeView::Session;
        first_doc.map(|id| Command::GetDocument { id })
    }

    pub fn on_document_loaded(&mut self, document: Document) {
        self.document = Some(document);
    }

    pub fn on_answer_received(&mut self, question_id: QuestionId, result: AnswerResult) {
        self.submitting_answer = false;
        self.last_level_after = Some(result.level_after);
        self.pending_scroll_to_evidence = Some(question_id);
        // Giữ nguyên kết quả lần trả lời đầu tiên nếu người dùng bấm lại.
        self.first_answers.entry(question_id).or_insert(result);
    }

    pub fn on_report_saved(&mut self, question_id: QuestionId) {
        self.reported_questions.insert(question_id);
        self.report_saved_for = Some(question_id);
        self.reporting = false;
    }

    pub fn show(&mut self, ui: &mut Ui) -> PracticeAction {
        match self.view {
            PracticeView::SetList => self.show_set_list(ui),
            PracticeView::Session => self.show_session(ui),
            PracticeView::Summary => self.show_summary(ui),
        }
    }

    fn show_set_list(&mut self, ui: &mut Ui) -> PracticeAction {
        let mut action = PracticeAction::None;

        ui.horizontal(|ui| {
            ui.heading("Chọn bài đọc hiểu");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Tải lại danh sách").clicked() {
                    self.loading_sets = true;
                    action = PracticeAction::Send(Command::ListSets);
                }
            });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Đọc hiểu offline, không cần mạng hay tài khoản học sinh")
                .size(14.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(16.0);

        if self.loading_sets && self.sets.is_empty() {
            ui.label(RichText::new("Đang tải danh sách bài đọc…").color(TEXT_MUTED));
            return action;
        }

        if self.sets.is_empty() {
            egui::Frame::group(ui.style())
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CARD_RADIUS)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Chưa có bộ câu hỏi nào sẵn sàng")
                            .font(bold_font(16.0)),
                    );
                    ui.label(
                        RichText::new(
                            "Bạn có thể bấm \"Tải lại danh sách\" hoặc nhờ người lớn nhập bài ở mục Nhập bài",
                        )
                        .color(TEXT_MUTED),
                    );
                });
            return action;
        }

        ScrollArea::vertical()
            .id_salt("practice_set_list")
            .show(ui, |ui| {
                for set in &self.sets {
                    let card_resp = egui::Frame::NONE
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
                            left: 24,
                            right: 20,
                            top: 20,
                            bottom: 20,
                        })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&set.title)
                                        .font(bold_font(18.0))
                                        .color(TEXT_PRIMARY),
                                );
                                origin_badge(ui, set.origin, set.ai_generated);
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("{} câu hỏi", set.questions))
                                    .size(13.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.add_space(12.0);
                            let btn_label = format!("Bắt đầu làm bài: {}", set.title);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(btn_label).color(Color32::WHITE),
                                    )
                                    .fill(ACCENT),
                                )
                                .clicked()
                            {
                                self.last_set_id = Some(set.id);
                                action =
                                    PracticeAction::Send(Command::StartPractice { set: set.id });
                            }
                        });
                    // Gáy sách chàm mảnh bên trái thẻ bài đọc
                    let rect = card_resp.response.rect;
                    let spine = egui::Rect::from_min_max(
                        egui::pos2(rect.left(), rect.top() + 8.0),
                        egui::pos2(rect.left() + 4.0, rect.bottom() - 8.0),
                    );
                    ui.painter().rect_filled(spine, 2.0, ACCENT);
                    ui.add_space(12.0);
                }
            });

        action
    }

    fn show_session(&mut self, ui: &mut Ui) -> PracticeAction {
        let mut action = PracticeAction::None;

        let Some(session) = self.session.clone() else {
            self.view = PracticeView::SetList;
            return action;
        };

        let total = session.questions.len();
        if total == 0 {
            ui.label("Bộ này chưa có câu hỏi nào");
            if ui.button("Quay lại danh sách bài").clicked() {
                self.view = PracticeView::SetList;
            }
            return action;
        }

        let idx = self.current_index.min(total - 1);
        let question = session.questions[idx].clone();
        let answer = self.first_answers.get(&question.id).cloned();

        // Thanh điều hướng phiên làm bài
        if ui.available_width() >= 560.0 {
            ui.horizontal_wrapped(|ui| {
                if ui.button("< Danh sách bài").clicked() {
                    self.view = PracticeView::SetList;
                    return;
                }
                ui.separator();
                ui.label(
                    RichText::new(format!("Câu {}/{total}", idx + 1))
                        .font(bold_font(15.0))
                        .color(TEXT_PRIMARY),
                );
                let progress_ratio = ((idx + 1) as f32 / total as f32).clamp(0.0, 1.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(egui::vec2(56.0, 6.0), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, 3.0, ACCENT_SOFT);
                let fill_rect = egui::Rect::from_min_size(
                    bar_rect.min,
                    egui::vec2(bar_rect.width() * progress_ratio, bar_rect.height()),
                );
                ui.painter().rect_filled(fill_rect, 3.0, ACCENT);
                badge(ui, level_label(question.level), ACCENT_SOFT, ACCENT);
                origin_badge(ui, question.origin, question.ai_generated);
            });
        } else {
            let mut back_clicked = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button("< Danh sách bài").clicked() {
                    back_clicked = true;
                    return;
                }
                ui.separator();
                ui.label(
                    RichText::new(format!("Câu {}/{total}", idx + 1))
                        .font(bold_font(15.0))
                        .color(TEXT_PRIMARY),
                );
            });
            if back_clicked {
                self.view = PracticeView::SetList;
                return action;
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                badge(ui, level_label(question.level), ACCENT_SOFT, ACCENT);
                origin_badge(ui, question.origin, question.ai_generated);
            });
        }
        ui.add_space(8.0);

        let evidence_spans = answer
            .as_ref()
            .map(|a| a.evidence.as_slice())
            .unwrap_or(&[]);
        let should_scroll = self.pending_scroll_to_evidence == Some(question.id);

        let is_wide = ui.available_width() >= 780.0;
        if is_wide {
            let total_w = (ui.available_width() - 16.0).max(400.0);
            let passage_w = total_w * 0.58;
            let question_w = total_w - passage_w;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(passage_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        if self.show_passage_panel(
                            ui,
                            evidence_spans,
                            answer.is_some(),
                            should_scroll,
                            false,
                        ) {
                            self.pending_scroll_to_evidence = None;
                        }
                    },
                );
                ui.add_space(16.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(question_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("practice_question_scroll")
                            .show(ui, |ui| {
                                if let Some(cmd) = self.show_question_panel(
                                    ui,
                                    &session,
                                    idx,
                                    &question,
                                    answer.as_ref(),
                                ) {
                                    action = PracticeAction::Send(cmd);
                                }
                            });
                    },
                );
            });
        } else {
            ScrollArea::vertical()
                .id_salt("practice_narrow_scroll")
                .show(ui, |ui| {
                    let passage_resp = ui.scope(|ui| {
                        self.show_passage_panel(
                            ui,
                            evidence_spans,
                            answer.is_some(),
                            should_scroll,
                            true,
                        )
                    });
                    if passage_resp.inner {
                        self.pending_scroll_to_evidence = None;
                        // Cuộn cả vùng cuộn ngoài trên màn hẹp để học sinh thấy ngay khung bài đọc & căn cứ.
                        ui.scroll_to_rect(passage_resp.response.rect, Some(egui::Align::TOP));
                    }
                    ui.add_space(12.0);
                    if let Some(cmd) =
                        self.show_question_panel(ui, &session, idx, &question, answer.as_ref())
                    {
                        action = PracticeAction::Send(cmd);
                    }
                });
        }

        action
    }

    fn show_passage_panel(
        &mut self,
        ui: &mut Ui,
        spans: &[Span],
        show_evidence: bool,
        scroll_to_evidence: bool,
        is_stacked: bool,
    ) -> bool {
        let mut did_scroll = false;
        let pad_x = if ui.available_width() < 520.0 { 16 } else { 24 };
        let pad_y = if is_stacked { 16 } else { 24 };
        let frame_resp = egui::Frame::NONE
            .fill(BG_PAPER)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CARD_RADIUS)
            .shadow(egui::Shadow {
                offset: [0, 2],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha(12),
            })
            .inner_margin(egui::Margin {
                left: pad_x,
                right: 16,
                top: pad_y,
                bottom: pad_y,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let Some(doc) = &self.document else {
                    ui.label(RichText::new("Đang tải bài đọc…").color(TEXT_MUTED));
                    return;
                };

                ui.label(
                    RichText::new(&doc.title)
                        .font(bold_font(20.0))
                        .color(TEXT_PRIMARY),
                );
                if show_evidence && !spans.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Phần tô nền bạc hà và gạch chân chàm là căn cứ cho câu hỏi hiện tại",
                        )
                        .small()
                        .color(TEXT_MUTED),
                    );
                }
                ui.add_space(8.0);
                let (rule_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(rule_rect, 0.0, RULE_SUBTLE);
                ui.add_space(if is_stacked { 8.0 } else { 12.0 });

                let segments = highlight_spans(&doc.text, spans);
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = (ui.available_width() - 16.0).max(120.0);

                let base_fmt = TextFormat {
                    font_id: egui::FontId::proportional(PASSAGE_FONT_SIZE),
                    color: TEXT_PRIMARY,
                    line_height: Some(PASSAGE_LINE_HEIGHT),
                    ..Default::default()
                };
                let hl_fmt = TextFormat {
                    font_id: egui::FontId::proportional(PASSAGE_FONT_SIZE),
                    color: EVIDENCE_TEXT,
                    background: EVIDENCE_BG,
                    underline: Stroke::new(2.0, EVIDENCE_UNDERLINE),
                    line_height: Some(PASSAGE_LINE_HEIGHT),
                    ..Default::default()
                };

                let mut first_highlight_char: Option<usize> = None;
                let mut char_cursor = 0usize;
                for seg in segments {
                    if seg.highlighted && first_highlight_char.is_none() {
                        first_highlight_char = Some(char_cursor);
                    }
                    char_cursor += seg.text.chars().count();
                    job.append(
                        seg.text,
                        0.0,
                        if seg.highlighted {
                            hl_fmt.clone()
                        } else {
                            base_fmt.clone()
                        },
                    );
                }

                let galley = ui.fonts_mut(|f| f.layout_job(job));
                let highlight_local_rect = first_highlight_char
                    .map(|idx| galley.pos_from_cursor(egui::text::CCursor::new(idx)));

                let scroll_output = ScrollArea::vertical()
                    .id_salt("passage_body_scroll")
                    .max_height(if is_stacked { 380.0 } else { 460.0 })
                    .show(ui, |ui| {
                        let resp = ui.label(galley);
                        if scroll_to_evidence && let Some(local_rect) = highlight_local_rect {
                            let target = local_rect.translate(resp.rect.min.to_vec2());
                            ui.scroll_to_rect(target, Some(egui::Align::Center));
                            did_scroll = true;
                        }
                    });
                self.last_passage_scroll_y = scroll_output.state.clamped_offset().y;
            });
        // Dải đánh dấu trang chàm mảnh ở mép trên trang sách
        let prect = frame_resp.response.rect;
        let bookmark = egui::Rect::from_min_max(
            egui::pos2(prect.left() + 12.0, prect.top()),
            egui::pos2(prect.right() - 12.0, prect.top() + 3.0),
        );
        ui.painter().rect_filled(bookmark, 1.5, ACCENT);
        did_scroll
    }

    fn show_question_panel(
        &mut self,
        ui: &mut Ui,
        session: &SessionView,
        idx: usize,
        question: &rc_contract::QuestionView,
        answer: Option<&AnswerResult>,
    ) -> Option<Command> {
        let mut command = None;

        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CARD_RADIUS)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(&question.stem)
                        .font(bold_font(17.0))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(12.0);

                let locked = answer.is_some() || self.submitting_answer;
                for (opt_idx, opt) in question.options.iter().enumerate() {
                    let letter = (b'A' + opt_idx as u8) as char;
                    let selected = self.selected_option == Some(opt.id);
                    let label = format!("{letter}. {}", opt.text);

                    let response = ui.add_enabled(!locked, egui::RadioButton::new(selected, label));
                    if response.clicked() && !locked {
                        self.selected_option = Some(opt.id);
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
                if answer.is_none() {
                    let can_submit = self.selected_option.is_some() && !self.submitting_answer;
                    let btn_text = if self.submitting_answer {
                        "Đang chấm…"
                    } else {
                        "Trả lời"
                    };
                    if ui
                        .add_enabled(
                            can_submit,
                            egui::Button::new(RichText::new(btn_text).color(Color32::WHITE))
                                .fill(ACCENT),
                        )
                        .clicked()
                        && let Some(option) = self.selected_option
                    {
                        self.submitting_answer = true;
                        command = Some(Command::SubmitAnswer {
                            session: session.id,
                            question: question.id,
                            option,
                        });
                    }
                } else if let Some(result) = answer {
                    let (bg, fg, heading) = if result.correct {
                        (OK_BG, OK_TEXT, "Chính xác")
                    } else {
                        (ERR_BG, ERR_TEXT, "Chưa đúng")
                    };

                    let correct_text = question
                        .options
                        .iter()
                        .enumerate()
                        .find(|(_, o)| o.id == result.correct_option)
                        .map(|(i, o)| format!("{}. {}", (b'A' + i as u8) as char, o.text))
                        .unwrap_or_default();

                    egui::Frame::NONE
                        .fill(bg)
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(heading).font(bold_font(15.0)).color(fg));
                            if !result.correct && !correct_text.is_empty() {
                                ui.label(
                                    RichText::new(format!("Đáp án đúng: {correct_text}")).color(fg),
                                );
                            }
                            ui.label(RichText::new(&result.explanation).color(TEXT_PRIMARY));
                            if let Some(date) = result.next_review {
                                ui.label(
                                    RichText::new(format!("Lịch ôn lại: {date}"))
                                        .small()
                                        .color(TEXT_MUTED),
                                );
                            }
                        });

                    if let Some(doc) = &self.document {
                        let quotes = extract_evidence_slices(&doc.text, &result.evidence);
                        if !quotes.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Căn cứ trong bài:")
                                    .font(bold_font(14.0))
                                    .color(TEXT_SECONDARY),
                            );
                            ui.add_space(4.0);
                            for quote in quotes {
                                let resp = egui::Frame::NONE
                                    .fill(EVIDENCE_BG)
                                    .corner_radius(egui::CornerRadius {
                                        nw: INNER_RADIUS,
                                        ne: INNER_RADIUS,
                                        sw: 2,
                                        se: 2,
                                    })
                                    .inner_margin(egui::Margin {
                                        left: 16,
                                        right: 12,
                                        top: 8,
                                        bottom: 8,
                                    })
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(RichText::new(quote).color(EVIDENCE_TEXT));
                                    });
                                let rect = resp.response.rect;
                                ui.painter().vline(
                                    rect.left() + 1.5,
                                    rect.top() + 2.0..=rect.bottom(),
                                    Stroke::new(3.0, EVIDENCE_UNDERLINE),
                                );
                                ui.painter().hline(
                                    rect.left()..=rect.right(),
                                    rect.bottom() - 1.0,
                                    Stroke::new(2.0, EVIDENCE_UNDERLINE),
                                );
                            }
                        }
                    }

                    ui.add_space(8.0);
                    let total = session.questions.len();
                    ui.horizontal_wrapped(|ui| {
                        let next_label = if idx + 1 < total {
                            "Câu tiếp theo"
                        } else {
                            "Xem kết quả"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(next_label).color(Color32::WHITE))
                                    .fill(ACCENT),
                            )
                            .clicked()
                        {
                            if idx + 1 < total {
                                self.current_index += 1;
                                self.selected_option = None;
                                self.reporting = false;
                                self.report_saved_for = None;
                                self.pending_scroll_to_evidence = None;
                                self.last_passage_scroll_y = 0.0;
                                let next_doc = session.questions[self.current_index].document;
                                if self.document.as_ref().map(|d| d.id) != Some(next_doc) {
                                    self.document = None;
                                    command = Some(Command::GetDocument { id: next_doc });
                                }
                            } else {
                                self.view = PracticeView::Summary;
                            }
                        }

                        if !self.reported_questions.contains(&question.id)
                            && ui.button("Báo câu sai").clicked()
                        {
                            self.reporting = !self.reporting;
                        }
                    });

                    if self.report_saved_for == Some(question.id) {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Đã lưu báo cáo trên máy (không gửi ra ngoài)")
                                .color(OK_TEXT),
                        );
                    } else if self.reporting {
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(WARN_BG)
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Chọn lý do báo sai (chỉ lưu trên máy):")
                                        .font(bold_font(14.0))
                                        .color(WARN_TEXT),
                                );
                                for reason in [
                                    ReportReason::WrongAnswer,
                                    ReportReason::TwoAnswers,
                                    ReportReason::WrongEvidence,
                                    ReportReason::Unsuitable,
                                    ReportReason::Other,
                                ] {
                                    ui.radio_value(
                                        &mut self.report_reason,
                                        reason,
                                        report_reason_label(reason),
                                    );
                                }
                                if ui.button("Gửi báo cáo").clicked() {
                                    command = Some(Command::ReportQuestion {
                                        id: question.id,
                                        reason: self.report_reason,
                                    });
                                }
                            });
                    }
                }
            });

        command
    }

    fn show_summary(&mut self, ui: &mut Ui) -> PracticeAction {
        let mut action = PracticeAction::None;
        let total = self
            .session
            .as_ref()
            .map(|s| s.questions.len())
            .unwrap_or(0);
        let correct = self.first_answers.values().filter(|r| r.correct).count();

        egui::Frame::NONE
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CARD_RADIUS)
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(560.0));
                ui.heading("Hoàn thành bài đọc");
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Kết quả: {correct}/{total} câu đúng"))
                        .font(bold_font(20.0))
                        .color(ACCENT),
                );
                if let Some(level) = self.last_level_after {
                    ui.label(format!("Mức hiện tại: {}", level_label(level)));
                }
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Quay lại danh sách bài").color(Color32::WHITE),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                    {
                        self.view = PracticeView::SetList;
                        self.session = None;
                        self.document = None;
                    }
                    if let Some(set_id) = self.last_set_id
                        && ui.button("Làm lại bài này").clicked()
                    {
                        action = PracticeAction::Send(Command::StartPractice { set: set_id });
                    }
                });
            });

        action
    }
}

fn badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(TAG_RADIUS)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).small().color(fg))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        });
}

fn origin_badge(ui: &mut Ui, origin: SetOrigin, ai_generated: bool) {
    let (bg, fg) = match origin {
        SetOrigin::Bundled => (ACCENT_SOFT, ACCENT),
        SetOrigin::AdultApproved => (OK_BG, OK_TEXT),
        SetOrigin::AiDraft => (WARN_BG, WARN_TEXT),
    };
    badge(ui, set_origin_label(origin), bg, fg);
    if ai_generated && origin != SetOrigin::AiDraft {
        badge(ui, AI_GENERATED_LABEL, WARN_BG, WARN_TEXT);
    }
}
