//! Giao diện egui của ReadClue. Chỉ phụ thuộc `rc-contract` (và `rc-fake` khi bật feature `fake`).

pub mod adult;
pub mod app;
pub mod import;
pub mod practice;
pub mod progress;
pub mod strings;
pub mod theme;

use std::sync::Arc;

use rc_contract::ReadClue;

/// Mở ứng dụng ReadClue với cài đặt `ReadClue` được truyền vào.
pub fn run(backend: Arc<dyn ReadClue>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ReadClue")
            .with_inner_size([1080.0, 740.0])
            .with_min_inner_size([480.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ReadClue",
        options,
        Box::new(move |_cc| Ok(Box::new(app::ReadClueApp::new(backend)))),
    )
}

/// Mở ứng dụng ReadClue chạy với dữ liệu giả `rc-fake`.
#[cfg(feature = "fake")]
pub fn run_fake() -> eframe::Result {
    run(Arc::new(rc_fake::Fake::new()))
}
