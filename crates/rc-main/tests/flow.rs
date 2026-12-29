//! Giao diện thật trên lõi thật và cơ sở dữ liệu tạm: nhập bộ `.readclue`, làm hết bài.
//! Kho khóa là bộ nhớ và không có CLI nào, nên không chạm Keychain và không gọi AI.
//! Đặt `READCLUE_SHOTS=<thư mục>` để lưu ảnh dựng bằng `wgpu` (không phải cửa sổ thật).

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

#[test]
fn a_reviewed_set_can_be_imported_and_finished_on_the_real_core() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("readclue.db");
    let set = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/vuon-rau.readclue");

    let mut app = open(&db);
    wait_for(&mut app, "Bắt đầu làm bài: Hạt đậu");

    app.state_mut().active_tab = Tab::Adult;
    click(&mut app, "Tôi xác nhận từ 18 tuổi");
    click(&mut app, "Vào khu người lớn");
    wait_for(&mut app, "Trạng thái:");
    app.state_mut().adult.import_set_path = set.to_str().unwrap().to_owned();
    click(&mut app, "Nhập tệp .readclue");
    wait_for(&mut app, "Đã nhập bộ câu hỏi: Vườn rau của ông.");
    shot(&mut app, "01-nhap-bo.png");

    app.state_mut().active_tab = Tab::Practice;
    click(&mut app, "Bắt đầu làm bài: Vườn rau của ông");
    // Câu giữa cố ý trả lời sai để thấy lõi chấm thật.
    let picks = [
        ("Tưới rau", "Chính xác!"),
        ("Ngọn cây", "Chưa đúng."),
        ("Rơm", "Chính xác!"),
    ];
    for (i, (pick, verdict)) in picks.into_iter().enumerate() {
        wait_for(&mut app, &format!("Câu {}/3", i + 1));
        click(&mut app, pick);
        click(&mut app, "Trả lời");
        wait_for(&mut app, verdict);
        wait_for(&mut app, "Căn cứ trong bài:");
        shot(&mut app, &format!("0{}-cau-{}.png", i + 2, i + 1));
        click(
            &mut app,
            if i < 2 {
                "Câu tiếp theo"
            } else {
                "Xem kết quả"
            },
        );
    }
    wait_for(&mut app, "Kết quả: 2/3 câu đúng");
    shot(&mut app, "05-ket-qua.png");
    drop(app);

    // Mở lại: bộ đã nhập còn trong cơ sở dữ liệu.
    let mut app = open(&db);
    wait_for(&mut app, "Bắt đầu làm bài: Vườn rau của ông");
    app.state_mut().active_tab = Tab::Review;
    app.step();
    wait_for(&mut app, "Ôn tập");
    shot(&mut app, "06-mo-lai-tien-do.png");
}
