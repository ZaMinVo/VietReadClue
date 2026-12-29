//! Chụp ảnh màn hình thật của `rc-app` bằng `egui_kittest` (`wgpu`) để kiểm mắt.
//! Chạy: `cargo test -p rc-app --test visual_capture -- --ignored`

use std::path::Path;
use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::ReadClueApp;
use rc_fake::Fake;

fn save_png(harness: &mut Harness<'_, ReadClueApp>, dir: &Path, name: &str) {
    let image = harness.render().expect("render wgpu frame");
    let path = dir.join(name);
    image.save(&path).expect("save png");
}

#[test]
#[ignore = "tạo ảnh chụp màn hình để kiểm mắt"]
fn capture_rc_app_screenshots() {
    let out = Path::new("screenshots");
    std::fs::create_dir_all(out).expect("mkdir screenshots");

    // 1. Màn danh sách bài kèm sẵn (mở lần đầu)
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 680.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();
    save_png(&mut harness, out, "01-set-list.png");

    // 2. Màn làm bài trước khi trả lời
    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();
    save_png(&mut harness, out, "02-practice-before-answer.png");

    // 3. Màn làm bài sau khi trả lời (có tô sáng căn cứ)
    harness.get_by_label_contains("A. ").click();
    harness.run();
    harness.get_by_label("Trả lời").click();
    harness.run();
    save_png(&mut harness, out, "03-practice-after-answer.png");

    // 4. Màn hình nhỏ (520x740)
    let fake_small = Arc::new(Fake::new());
    let mut small = Harness::builder()
        .with_size(egui::vec2(520.0, 740.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake_small),
        );
    small.run();
    small.get_by_label_contains("Bắt đầu làm bài").click();
    small.run();
    small.get_by_label_contains("A. ").click();
    small.run();
    small.get_by_label("Trả lời").click();
    small.run();
    save_png(&mut small, out, "04-practice-small-screen.png");
}
