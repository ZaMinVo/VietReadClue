pub mod passage;

use eframe::egui;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

/// Nạp phông hệ thống macOS có đủ dấu tiếng Việt (vì `Ubuntu-Light` mặc định của egui 0.38.1 thiếu `ọ` U+1ECD và panic).
pub fn install_vietnamese_font(ctx: &egui::Context) {
    let candidates = [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "vi_system".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "vi_system".to_owned());
            }
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                list.push("vi_system".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpikeTab {
    ImeTelexVni,
    MultiLineSelect,
    QuizAndA11y,
}

pub struct SpikeApp {
    pub tab: SpikeTab,
    pub ime_text: String,
    pub ime_events: VecDeque<String>,
    pub passage_text: String,
    pub selected_range_bytes: Option<(usize, usize)>,
    pub selected_preview: String,
    pub highlight_evidence: bool,
    pub selected_option: Option<usize>,
    pub submitted: bool,
    pub last_frame_ms: f32,
    pub passage_word_count: usize,
    last_frame_start: Option<Instant>,
    pub font_note: String,
    font_installed: bool,
}

impl Default for SpikeApp {
    fn default() -> Self {
        let passage_text = passage::build_passage_1500_words();
        let passage_word_count = passage_text.split_whitespace().count();
        Self {
            tab: SpikeTab::ImeTelexVni,
            ime_text: "Thử gõ Telex/VNI ở đây: tiếng Việt, đường phố, người đọc hiểu, ẫ ệ ổ ữ đ Đ."
                .to_owned(),
            ime_events: VecDeque::new(),
            passage_text,
            selected_range_bytes: None,
            selected_preview: String::new(),
            highlight_evidence: true,
            selected_option: None,
            submitted: false,
            last_frame_ms: 0.0,
            passage_word_count,
            last_frame_start: None,
            font_note: "eframe 0.38.1 + Arial.ttf hệ thống (Ubuntu-Light mặc định thiếu glyph tiếng Việt)"
                .to_owned(),
            font_installed: false,
        }
    }
}

impl SpikeApp {
    pub fn record_ime_events(&mut self, ctx: &egui::Context) {
        ctx.input(|input| {
            for ev in &input.events {
                match ev {
                    egui::Event::Ime(ime) => {
                        self.push_event(format!("IME: {ime:?}"));
                    }
                    egui::Event::Text(t) => {
                        self.push_event(format!("Text: {t:?}"));
                    }
                    egui::Event::Copy => {
                        self.push_event("Copy".to_owned());
                    }
                    _ => {}
                }
            }
        });
    }

    fn push_event(&mut self, line: String) {
        self.ime_events.push_front(line);
        while self.ime_events.len() > 20 {
            self.ime_events.pop_back();
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        if !self.font_installed {
            install_vietnamese_font(ui.ctx());
            self.font_installed = true;
        }
        let frame_start = Instant::now();
        if let Some(prev) = self.last_frame_start {
            self.last_frame_ms = prev.elapsed().as_secs_f32() * 1000.0;
        }
        self.last_frame_start = Some(frame_start);

        self.record_ime_events(ui.ctx());

        egui::Panel::top("spike_header").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("ReadClue Spike B3 — egui 0.38.1");
                ui.separator();
                ui.selectable_value(&mut self.tab, SpikeTab::ImeTelexVni, "1. Gõ Telex/VNI");
                ui.selectable_value(
                    &mut self.tab,
                    SpikeTab::MultiLineSelect,
                    "2. Bôi chọn & 1.500 từ",
                );
                ui.selectable_value(
                    &mut self.tab,
                    SpikeTab::QuizAndA11y,
                    "3. Câu hỏi & VoiceOver",
                );
            });
        });

        egui::Panel::bottom("spike_status").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Văn bản mẫu: {} từ", self.passage_word_count));
                ui.separator();
                ui.label(format!("Khung hình trước: {:.2} ms", self.last_frame_ms));
                ui.separator();
                ui.label(&self.font_note);
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            SpikeTab::ImeTelexVni => self.show_ime_tab(ui),
            SpikeTab::MultiLineSelect => self.show_passage_tab(ui),
            SpikeTab::QuizAndA11y => self.show_quiz_tab(ui),
        });
    }

    fn show_ime_tab(&mut self, ui: &mut egui::Ui) {
        ui.label("Mục tiêu: kiểm tra mất/lặp chữ khi gõ Telex và VNI (macOS bộ gõ, EVKey/OpenKey).");
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if ui.button("Xóa ô gõ").clicked() {
                self.ime_text.clear();
                self.ime_events.clear();
            }
            if ui.button("Chèn câu mẫu có dấu").clicked() {
                self.ime_text =
                    "Hôm nay trời đẹp, học sinh lớp bảy đọc hiểu văn bản tiếng Việt.".to_owned();
            }
        });

        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::multiline(&mut self.ime_text)
                .id_salt("b3_ime_editor")
                .desired_width(f32::INFINITY)
                .desired_rows(8)
                .hint_text("Gõ tiếng Việt bằng Telex hoặc VNI tại đây..."),
        );

        ui.add_space(8.0);
        let char_count = self.ime_text.chars().count();
        let byte_count = self.ime_text.len();
        let word_count = self.ime_text.split_whitespace().count();
        ui.label(format!(
            "Thống kê ô gõ: {word_count} từ · {char_count} ký tự · {byte_count} byte UTF-8"
        ));

        ui.add_space(4.0);
        let tail: String = self.ime_text.chars().rev().take(24).collect::<Vec<_>>().into_iter().rev().collect();
        ui.label(format!("24 ký tự cuối: {tail:?}"));

        ui.add_space(8.0);
        ui.strong("Nhật ký sự kiện IME/Text gần nhất (tối đa 20):");
        egui::ScrollArea::vertical()
            .id_salt("ime_event_log")
            .max_height(180.0)
            .show(ui, |ui| {
                if self.ime_events.is_empty() {
                    ui.weak("Chưa ghi nhận sự kiện IME/Text nào.");
                } else {
                    for line in &self.ime_events {
                        ui.monospace(line);
                    }
                }
            });
    }

    fn show_passage_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.highlight_evidence, "Tô sáng câu căn cứ mẫu");
            ui.separator();
            ui.label(format!(
                "Tổng số: {} từ · {} byte",
                self.passage_word_count,
                self.passage_text.len()
            ));
        });

        ui.add_space(4.0);
        if let Some((start, end)) = self.selected_range_bytes {
            ui.label(format!(
                "Vùng đang bôi: byte {start}..{end} ({} byte)",
                end.saturating_sub(start)
            ));
            ui.group(|ui| {
                ui.label(egui::RichText::new(&self.selected_preview).italics());
            });
        } else {
            ui.weak("Mẹo: kéo chuột hoặc giữ Shift + mũi tên để bôi chọn nhiều dòng trong văn bản bên dưới.");
        }

        ui.add_space(6.0);
        let highlight_enabled = self.highlight_evidence;
        let evidence = passage::EVIDENCE_QUOTE;
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let text = buf.as_str();
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = wrap_width;

            let base_fmt = egui::TextFormat {
                font_id: egui::FontId::proportional(15.5),
                color: ui.visuals().text_color(),
                ..Default::default()
            };

            if highlight_enabled {
                if let Some(pos) = text.find(evidence) {
                    let end = pos + evidence.len();
                    job.append(&text[..pos], 0.0, base_fmt.clone());
                    let mut hl = base_fmt.clone();
                    hl.background = egui::Color32::from_rgb(255, 240, 150);
                    hl.color = egui::Color32::from_rgb(25, 25, 25);
                    job.append(&text[pos..end], 0.0, hl);
                    job.append(&text[end..], 0.0, base_fmt);
                } else {
                    job.append(text, 0.0, base_fmt);
                }
            } else {
                job.append(text, 0.0, base_fmt);
            }

            ui.fonts_mut(|f| f.layout_job(job))
        };

        let mut view_text = self.passage_text.as_str();
        egui::ScrollArea::vertical()
            .id_salt("passage_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let output = egui::TextEdit::multiline(&mut view_text)
                    .id_salt("b3_passage_viewer")
                    .desired_width(f32::INFINITY)
                    .interactive(true)
                    .frame(egui::Frame::NONE)
                    .layouter(&mut layouter)
                    .show(ui);

                if let Some(cursor_range) = output.cursor_range {
                    let a = cursor_range.primary.index.0;
                    let b = cursor_range.secondary.index.0;
                    if a != b {
                        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                        let chars: Vec<(usize, char)> =
                            self.passage_text.char_indices().collect();
                        let start_byte = chars.get(lo).map(|(i, _)| *i).unwrap_or(self.passage_text.len());
                        let end_byte = chars.get(hi).map(|(i, _)| *i).unwrap_or(self.passage_text.len());
                        if start_byte < end_byte {
                            self.selected_range_bytes = Some((start_byte, end_byte));
                            let slice = &self.passage_text[start_byte..end_byte];
                            let preview: String = slice.chars().take(180).collect();
                            self.selected_preview = if slice.chars().count() > 180 {
                                format!("{preview}…")
                            } else {
                                preview
                            };
                        }
                    }
                }
            });
    }

    fn show_quiz_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Câu hỏi đọc hiểu mẫu (kiểm tra bàn phím & VoiceOver)");
        ui.add_space(6.0);
        ui.label(egui::RichText::new(passage::QUESTION_STEM).size(17.0).strong());
        ui.add_space(8.0);

        for (idx, opt) in passage::QUESTION_OPTIONS.iter().enumerate() {
            let letter = (b'A' + idx as u8) as char;
            let selected = self.selected_option == Some(idx);
            if ui
                .radio(selected, format!("{letter}. {opt}"))
                .clicked()
            {
                self.selected_option = Some(idx);
                self.submitted = false;
            }
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let can_submit = self.selected_option.is_some();
            if ui
                .add_enabled(can_submit, egui::Button::new("Nộp bài"))
                .clicked()
            {
                self.submitted = true;
            }
            if ui.button("Làm lại").clicked() {
                self.selected_option = None;
                self.submitted = false;
            }
        });

        ui.add_space(10.0);
        if self.submitted {
            if self.selected_option == Some(passage::CORRECT_OPTION_INDEX) {
                ui.colored_label(
                    egui::Color32::from_rgb(20, 120, 50),
                    "Chính xác! Căn cứ trong bài đọc:",
                );
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(175, 45, 35),
                    "Chưa đúng. Đáp án đúng là B. Căn cứ trong bài đọc:",
                );
            }
            ui.group(|ui| {
                ui.label(passage::EVIDENCE_QUOTE);
            });
        } else if self.selected_option.is_none() {
            ui.weak("Dùng phím Tab để di chuyển, Space/Enter để chọn đáp án rồi bấm Nộp bài.");
        }
    }
}

impl eframe::App for SpikeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}
