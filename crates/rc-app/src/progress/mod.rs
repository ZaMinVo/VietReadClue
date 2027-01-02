//! Màn ôn tập câu sai, thống kê, xuất và xóa dữ liệu học sinh (task 5.3).

use std::path::PathBuf;

use egui::{Color32, RichText, ScrollArea, Stroke, Ui};
use rc_contract::{Analytics, Command, Rate};

use crate::strings::{kind_label, level_label};
use crate::theme::{
    ACCENT, ACCENT_SOFT, BORDER_SUBTLE, ERR_BG, ERR_TEXT, INNER_RADIUS, OK_BG, OK_TEXT, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, WARN_BG, WARN_TEXT, bold_font, paint_left_spine, paper_card,
    section_rule,
};

pub enum ProgressAction {
    None,
    Send(Command),
}

pub struct ProgressState {
    pub analytics: Option<Analytics>,
    pub loading: bool,
    pub export_path: String,
    pub export_notice: Option<String>,
    pub confirm_delete: bool,
    pub delete_notice: Option<String>,
    pub loaded_once: bool,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            analytics: None,
            loading: false,
            export_path: crate::default_export_path("readclue-du-lieu.json"),
            export_notice: None,
            confirm_delete: false,
            delete_notice: None,
            loaded_once: false,
        }
    }
}

impl ProgressState {
    pub fn on_analytics_loaded(&mut self, analytics: Analytics) {
        self.analytics = Some(analytics);
        self.loading = false;
        self.loaded_once = true;
    }

    pub fn on_exported(&mut self, path: PathBuf, bytes: u64) {
        self.export_notice = Some(format!(
            "Đã xuất dữ liệu học sinh tới {} ({bytes} byte)",
            path.display()
        ));
    }

    pub fn on_deleted(&mut self) {
        self.confirm_delete = false;
        self.delete_notice = Some("Đã xóa toàn bộ dữ liệu học sinh trên máy này".to_owned());
    }

    pub fn show(&mut self, ui: &mut Ui) -> ProgressAction {
        let mut action = ProgressAction::None;

        ScrollArea::vertical()
            .id_salt("rc_progress_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Ôn tập & Tiến độ");
                    if ui.button("Làm mới").clicked() {
                        self.loading = true;
                        action = ProgressAction::Send(Command::GetAnalytics);
                    }
                });
                ui.add_space(12.0);

                if self.loading && self.analytics.is_none() {
                    ui.label(RichText::new("Đang tải thống kê…").color(TEXT_MUTED));
                    return;
                }

                // 1. Ôn câu sai
                let review_resp = paper_card(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Ôn câu sai")
                            .font(bold_font(18.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(8.0);
                    let due = self.analytics.as_ref().map(|a| a.due_reviews).unwrap_or(0);
                    if due == 0 {
                        ui.label(
                            RichText::new(
                                "Chưa có câu sai cần ôn lại. Hãy tiếp tục luyện đọc để giữ nhịp học.",
                            )
                            .color(TEXT_MUTED),
                        );
                    } else {
                        ui.label(format!("Bạn có {due} câu sai đến hạn cần ôn lại"));
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Bắt đầu ôn tập").color(Color32::WHITE),
                                )
                                .fill(ACCENT),
                            )
                            .clicked()
                        {
                            action = ProgressAction::Send(Command::StartReview);
                        }
                    }
                });
                paint_left_spine(ui, review_resp.response.rect, ACCENT);

                ui.add_space(12.0);

                // 2. Thống kê học tập
                let stats_resp = paper_card(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Thống kê làm bài")
                            .font(bold_font(18.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(8.0);

                    let Some(analytics) = self.analytics.as_ref() else {
                        ui.label(RichText::new("Chưa có dữ liệu làm bài").color(TEXT_MUTED));
                        return;
                    };

                    if analytics.answered == 0 {
                        egui::Frame::NONE
                            .fill(WARN_BG)
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(
                                        "Chưa có dữ liệu làm bài. Hãy hoàn thành một bài đọc để xem thống kê.",
                                    )
                                    .color(WARN_TEXT),
                                );
                            });
                        ui.add_space(8.0);
                    } else {
                        ui.label(
                            RichText::new(format!("Tổng số câu đã trả lời: {}", analytics.answered))
                                .font(bold_font(15.0)),
                        );
                        ui.add_space(8.0);
                    }

                    ui.label(RichText::new("Theo mức độ").font(bold_font(15.0)));
                    ui.add_space(4.0);
                    for (level, rate) in &analytics.by_level {
                        show_rate_row(ui, level_label(*level), *rate);
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("Theo dạng câu hỏi").font(bold_font(15.0)));
                    ui.add_space(4.0);
                    for (kind, rate) in &analytics.by_kind {
                        show_rate_row(ui, kind_label(*kind), *rate);
                    }
                });
                paint_left_spine(ui, stats_resp.response.rect, ACCENT);

                ui.add_space(12.0);

                // 3. Xuất & xóa dữ liệu học sinh
                let data_resp = paper_card(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Quản lý dữ liệu trên máy")
                            .font(bold_font(18.0))
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    section_rule(ui);
                    ui.add_space(8.0);

                    if let Some(msg) = &self.export_notice {
                        ok_banner(ui, msg);
                        ui.add_space(8.0);
                    }
                    if let Some(msg) = &self.delete_notice {
                        ok_banner(ui, msg);
                        ui.add_space(8.0);
                    }

                    ui.label("Đường dẫn tệp xuất dữ liệu:");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.export_path)
                                .desired_width(320.0)
                                .hint_text("readclue-du-lieu.json"),
                        );
                        let can_export = !self.export_path.trim().is_empty();
                        if ui
                            .add_enabled(can_export, egui::Button::new("Xuất dữ liệu"))
                            .clicked()
                        {
                            self.export_notice = None;
                            action = ProgressAction::Send(Command::ExportStudentData {
                                path: PathBuf::from(self.export_path.trim()),
                            });
                        }
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    if !self.confirm_delete {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Xóa dữ liệu học sinh").color(ERR_TEXT),
                                )
                                .stroke(Stroke::new(1.0, ERR_TEXT)),
                            )
                            .clicked()
                        {
                            self.confirm_delete = true;
                            self.delete_notice = None;
                        }
                    } else {
                        egui::Frame::NONE
                            .fill(ERR_BG)
                            .stroke(Stroke::new(1.0, ERR_TEXT))
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(
                                        "Bạn chắc chắn muốn xóa toàn bộ lượt làm bài và lịch ôn tập?",
                                    )
                                    .font(bold_font(14.5))
                                    .color(ERR_TEXT),
                                );
                                ui.label(
                                    RichText::new("Hành động này không thể hoàn tác").color(TEXT_PRIMARY),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Xác nhận xóa").color(Color32::WHITE),
                                            )
                                            .fill(ERR_TEXT),
                                        )
                                        .clicked()
                                    {
                                        action = ProgressAction::Send(Command::DeleteStudentData);
                                    }
                                    if ui.button("Hủy").clicked() {
                                        self.confirm_delete = false;
                                    }
                                });
                            });
                    }
                });
                paint_left_spine(ui, data_resp.response.rect, BORDER_SUBTLE);
            });

        action
    }
}

fn show_rate_row(ui: &mut Ui, label: &str, rate: Rate) {
    let avail = ui.available_width();
    let label_w = if avail < 440.0 { 96.0 } else { 120.0 };
    let value_w = if avail < 440.0 { 84.0 } else { 96.0 };
    let gap = 8.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(label_w);
                ui.label(RichText::new(label).color(TEXT_SECONDARY));
            },
        );
        match rate {
            Rate::NotEnough { answered } => {
                ui.label(
                    RichText::new(format!("Chưa đủ dữ liệu ({answered} câu)")).color(TEXT_MUTED),
                );
            }
            Rate::Percent { correct, answered } => {
                let ratio = if answered == 0 {
                    0.0
                } else {
                    (correct as f32) / (answered as f32)
                };
                let pct = (ratio * 100.0).round() as u32;
                let bar_w = (avail - label_w - value_w - gap * 2.0).clamp(64.0, 180.0);
                let bar_size = egui::vec2(bar_w, 8.0);
                let (rect, _) = ui.allocate_exact_size(bar_size, egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 4.0, ACCENT_SOFT);
                let fill_w = (rect.width() * ratio.clamp(0.0, 1.0)).max(0.0);
                if fill_w > 0.0 {
                    let fill_rect =
                        egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
                    painter.rect_filled(fill_rect, 4.0, ACCENT);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(value_w, 20.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(value_w);
                        ui.label(
                            RichText::new(format!("{pct}% ({correct}/{answered})"))
                                .color(TEXT_PRIMARY),
                        );
                    },
                );
            }
        }
    });
    ui.add_space(4.0);
}

fn ok_banner(ui: &mut Ui, message: &str) {
    egui::Frame::NONE
        .fill(OK_BG)
        .corner_radius(INNER_RADIUS)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(message).color(OK_TEXT));
        });
}
