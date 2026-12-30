//! Xóa bài kèm sẵn ở hai khu: giao diện thật trên lõi thật và cơ sở dữ liệu tạm.
//! Không mở cửa sổ, không chạm Keychain hay dữ liệu của người dùng.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_ai::secrets::MemoryStore;
use rc_app::app::{ReadClueApp, Tab};
use rc_service::{Service, SystemEngines};

type App = Harness<'static, ReadClueApp>;

fn open(db: &Path) -> App {
    let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
    let service = Service::open(db, Arc::new(engines)).expect("mở cơ sở dữ liệu");
    let mut builder = Harness::builder().with_size(egui::vec2(1080.0, 900.0));
    if std::env::var_os("READCLUE_SHOTS").is_some() {
        builder = builder.wgpu();
    }
    builder.build_ui_state(
        |ui, app: &mut ReadClueApp| app.render_ui(ui),
        ReadClueApp::new(Arc::new(service)),
    )
}

/// Lõi chạy trên luồng riêng: chạy khung hình tới khi nhãn hiện ra.
fn wait_for(app: &mut App, label: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        app.step();
        if app.query_all_by_label_contains(label).next().is_some() {
            app.step();
            return;
        }
        assert!(Instant::now() < end, "không thấy \"{label}\"");
        thread::sleep(Duration::from_millis(10));
    }
}

fn click(app: &mut App, label: &str) {
    wait_for(app, label);
    // 10 bài kèm sẵn đẩy nhiều nút xuống dưới mép màn hình: cuộn tới rồi mới bấm.
    app.get_by_label_contains(label).scroll_to_me();
    app.run_steps(30);
    app.get_by_label_contains(label).click();
    app.step();
}

fn shot(app: &mut App, name: &str) {
    let Some(dir) = std::env::var_os("READCLUE_SHOTS").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("tạo thư mục ảnh");
    app.step();
    let image = app.render().expect("dựng khung hình");
    image.save(dir.join(name)).expect("lưu ảnh");
}

/// Đổi thẻ rồi chạy tới khi số nút "Xóa" đúng như chờ đợi.
fn wait_for_delete_buttons(app: &mut App, expected: usize) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        app.step();
        let count = app.query_all_by_label("Xóa").count();
        if count == expected {
            return;
        }
        assert!(Instant::now() < end, "thấy {count} nút Xóa, chờ {expected}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn enter_adult_area(app: &mut App) {
    app.state_mut().active_tab = Tab::Adult;
    click(app, "Tôi xác nhận từ 18 tuổi");
    click(app, "Vào khu người lớn");
    wait_for(app, "Rời khu người lớn");
}

#[test]
fn only_the_adult_area_deletes_a_bundled_document_on_the_real_core() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("readclue.db");

    let mut app = open(&db);
    wait_for(&mut app, "Bắt đầu làm bài: Hạt đậu");
    app.state_mut().active_tab = Tab::Import;
    wait_for(&mut app, "Hạt đậu");
    wait_for_delete_buttons(&mut app, 0);
    shot(&mut app, "01-hoc-sinh.png");

    enter_adult_area(&mut app);
    app.state_mut().active_tab = Tab::Import;
    wait_for_delete_buttons(&mut app, 10);
    let first = app.get_all_by_label("Xóa").next().unwrap();
    first.scroll_to_me();
    app.run_steps(30);
    app.get_all_by_label("Xóa").next().unwrap().click();
    wait_for(&mut app, "Bài kèm sẵn sẽ không tự hồi lại");
    shot(&mut app, "02-xac-nhan.png");
    click(&mut app, "Xác nhận xóa");
    wait_for_delete_buttons(&mut app, 9);
    shot(&mut app, "03-da-xoa.png");

    app.state_mut().active_tab = Tab::Adult;
    click(&mut app, "Rời khu người lớn");
    wait_for(&mut app, "Vào khu người lớn");
    app.state_mut().active_tab = Tab::Import;
    wait_for_delete_buttons(&mut app, 0);
    drop(app);

    // Mở lại: bài đã xóa không tự hồi lại.
    let mut app = open(&db);
    enter_adult_area(&mut app);
    app.state_mut().active_tab = Tab::Import;
    wait_for_delete_buttons(&mut app, 9);
}
