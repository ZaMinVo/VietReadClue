use rc_spike_egui::SpikeApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([640.0, 480.0])
            .with_title("ReadClue Spike B3 — egui 0.38.1"),
        ..Default::default()
    };

    eframe::run_native(
        "ReadClue Spike B3",
        options,
        Box::new(|cc| {
            rc_spike_egui::install_vietnamese_font(&cc.egui_ctx);
            Ok(Box::new(SpikeApp::default()))
        }),
    )
}
