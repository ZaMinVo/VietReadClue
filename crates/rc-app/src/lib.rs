//! Giao diện egui của VietReadClue. Chỉ phụ thuộc `rc-contract` (và `rc-fake` khi bật feature `fake`).

pub mod adult;
pub mod app;
pub mod import;
pub mod practice;
pub mod progress;
pub mod strings;
pub mod theme;

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, RichText, Stroke, Ui};
use rc_contract::ReadClue;

/// Tên hiển thị của ứng dụng (không ảnh hưởng đường dẫn dữ liệu hay Keychain).
pub const APP_DISPLAY_NAME: &str = "VietReadClue";
pub const FATAL_WINDOW_TITLE: &str = "VietReadClue — Lỗi khởi động";

/// Chọn đường dẫn xuất mặc định tuyệt đối trong thư mục người dùng (`Downloads` → `Documents` → `HOME`).
/// Nếu không xác định được `HOME` hợp lệ thì giữ nguyên tên tệp để không panic.
pub fn default_export_path(filename: &str) -> String {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    if let Some(home) = home {
        for sub in ["Downloads", "Documents"] {
            let candidate = home.join(sub);
            if candidate.is_dir() {
                return candidate.join(filename).to_string_lossy().into_owned();
            }
        }
        return home.join(filename).to_string_lossy().into_owned();
    }
    filename.to_owned()
}

/// Cửa sổ thông báo lỗi nghiêm trọng khi không mở được cơ sở dữ liệu / thư mục dữ liệu.
pub struct FatalErrorApp {
    pub title: String,
    pub detail: String,
    theme_applied: bool,
}

impl FatalErrorApp {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            theme_applied: false,
        }
    }

    pub fn render_ui(&mut self, ui: &mut Ui) {
        if !self.theme_applied {
            theme::apply_theme(ui.ctx());
            self.theme_applied = true;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::Frame::NONE
                .fill(theme::ERR_BG)
                .stroke(Stroke::new(1.0, theme::ERR_TEXT))
                .corner_radius(8)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(&self.title)
                            .font(theme::bold_font(18.0))
                            .color(theme::ERR_TEXT),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(&self.detail).color(theme::TEXT_PRIMARY));
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Đóng").color(Color32::WHITE))
                                .fill(theme::ERR_TEXT),
                        )
                        .clicked()
                    {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
        });
    }
}

impl eframe::App for FatalErrorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }
}

/// Mở cửa sổ báo lỗi khởi động để app không tắt im khi mở CSDL lỗi.
pub fn run_fatal_error(title: impl Into<String>, detail: impl Into<String>) -> eframe::Result {
    let title = title.into();
    let detail = detail.into();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(FATAL_WINDOW_TITLE)
        .with_inner_size([560.0, 260.0])
        .with_min_inner_size([400.0, 200.0]);
    if let Ok(icon) = theme::load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        FATAL_WINDOW_TITLE,
        options,
        Box::new(move |_cc| Ok(Box::new(FatalErrorApp::new(title, detail)))),
    )
}

/// Mở ứng dụng VietReadClue với cài đặt `ReadClue` được truyền vào.
pub fn run(backend: Arc<dyn ReadClue>) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_DISPLAY_NAME)
        .with_inner_size([1080.0, 740.0])
        .with_min_inner_size([480.0, 560.0]);
    if let Ok(icon) = theme::load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_DISPLAY_NAME,
        options,
        Box::new(move |_cc| Ok(Box::new(app::ReadClueApp::new(backend)))),
    )
}

/// Mở ứng dụng VietReadClue chạy với dữ liệu giả `rc-fake`.
#[cfg(feature = "fake")]
pub fn run_fake() -> eframe::Result {
    run(Arc::new(rc_fake::Fake::new()))
}
