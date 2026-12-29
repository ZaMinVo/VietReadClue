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

    // 5. Màn Ôn tập & Tiến độ (có trạng thái trống + "Chưa đủ dữ liệu")
    let fake_progress = Arc::new(Fake::new());
    let mut progress_app = ReadClueApp::new(fake_progress);
    progress_app.active_tab = rc_app::app::Tab::Review;
    let mut progress_h = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), progress_app);
    progress_h.run();
    save_png(&mut progress_h, out, "05-progress.png");

    // 6. Màn Nhập bài
    let fake_import = Arc::new(Fake::new());
    let mut import_app = ReadClueApp::new(fake_import);
    import_app.active_tab = rc_app::app::Tab::Import;
    let mut import_h = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), import_app);
    import_h.run();
    import_h.state_mut().import.title = "Khu vườn trên sân thượng".to_owned();
    import_h.state_mut().import.text =
        "Mỗi sáng thứ bảy, nhóm bạn cùng nhau tưới nước cho những luống rau nhỏ.".to_owned();
    import_h.run();
    import_h.get_by_label("Kiểm tra bản nháp").click();
    import_h.run();
    save_png(&mut import_h, out, "06-import.png");

    // 7. Khu người lớn (đã vào, đăng nhập, đồng ý, tạo và mở duyệt bộ nháp)
    let fake_adult = Arc::new(Fake::new());
    let mut adult_app = ReadClueApp::new(fake_adult);
    adult_app.active_tab = rc_app::app::Tab::Adult;
    let mut adult_h = Harness::builder()
        .with_size(egui::vec2(1080.0, 820.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), adult_app);
    adult_h.run();
    adult_h
        .get_by_label_contains("Tôi xác nhận từ 18 tuổi")
        .click();
    adult_h.run();
    adult_h.get_by_label("Vào khu người lớn").click();
    adult_h.run();
    adult_h.get_by_label("Xem trước nội dung gửi").click();
    adult_h.run();
    adult_h
        .get_by_label_contains("Tôi đồng ý gửi văn bản")
        .click();
    adult_h.run();
    adult_h.get_by_label("Ghi nhận đồng ý").click();
    adult_h.run();
    adult_h.get_by_label("Tạo câu hỏi").click();
    adult_h.run();
    adult_h
        .get_all_by_label("Mở duyệt")
        .next()
        .expect("Mở duyệt")
        .click();
    adult_h.run();
    save_png(&mut adult_h, out, "07-adult-review.png");

    // 8. Thẻ đồng ý mới với Khóa API Anthropic (hiện tên nhà cung cấp, giữ 30 ngày, mô hình dự phòng, xem trước đầy đủ)
    let fake_consent = Arc::new(Fake::new());
    let mut consent_app = ReadClueApp::new(fake_consent);
    consent_app.active_tab = rc_app::app::Tab::Adult;
    let mut consent_h = Harness::builder()
        .with_size(egui::vec2(1080.0, 920.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), consent_app);
    consent_h.run();
    consent_h
        .get_by_label_contains("Tôi xác nhận từ 18 tuổi")
        .click();
    consent_h.run();
    consent_h.get_by_label("Vào khu người lớn").click();
    consent_h.run();
    consent_h.get_by_label("Khóa API Anthropic").click();
    consent_h.run();
    consent_h.get_by_label("Xem trước nội dung gửi").click();
    consent_h.run();
    save_png(&mut consent_h, out, "08-adult-consent-api-key.png");
}
