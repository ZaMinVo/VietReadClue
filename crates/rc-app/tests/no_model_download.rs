//! Yêu cầu "Không đạt thì không phát hành": bản này không có đường tải mô hình trên máy.

use std::sync::{Arc, Mutex};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_app::strings::engine_label;
use rc_contract::{Command, EngineId, EngineState, Event, EventBody, JobId, ReadClue, Reply};
use rc_fake::Fake;

/// Ép trạng thái của mô hình trên máy để thử từng trạng thái.
struct LocalModel {
    inner: Fake,
    state: EngineState,
    commands: Mutex<Vec<Command>>,
}

impl ReadClue for LocalModel {
    fn submit(&self, cmd: Command) -> JobId {
        self.commands.lock().unwrap().push(cmd.clone());
        self.inner.submit(cmd)
    }

    fn cancel(&self, job: JobId) {
        self.inner.cancel(job);
    }

    fn drain_events(&self) -> Vec<Event> {
        let mut events = self.inner.drain_events();
        for event in &mut events {
            if let EventBody::Done(Reply::Engines(engines)) = &mut event.body {
                for engine in engines {
                    if engine.id == EngineId::LocalGemma {
                        engine.state = self.state;
                    }
                }
            }
        }
        events
    }

    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.inner.set_waker(wake);
    }
}

/// Lõi thật trả trạng thái này cho mô hình trên máy ở bản không có mô hình.
#[test]
fn adult_area_offers_no_model_download_when_not_in_this_build() {
    assert_no_download(EngineState::NotInThisBuild, "Chưa có trong bản này");
}

/// Trạng thái dễ kéo theo nút tải nhất.
#[test]
fn adult_area_offers_no_model_download_when_model_is_missing() {
    assert_no_download(
        EngineState::ModelMissing {
            bytes: 3_000_000_000,
        },
        "Chưa tải mô hình",
    );
}

fn assert_no_download(state: EngineState, state_text: &str) {
    let backend = Arc::new(LocalModel {
        inner: Fake::new(),
        state,
        commands: Mutex::new(Vec::new()),
    });
    let mut app = ReadClueApp::new(backend.clone());
    app.active_tab = Tab::Adult;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1080.0, 2600.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();
    harness
        .get_by_label_contains("Tôi xác nhận từ 18 tuổi")
        .click();
    harness.run();
    harness.get_by_label("Vào khu người lớn").click();
    harness.run();

    harness
        .get_by_label(engine_label(EngineId::LocalGemma))
        .click();
    harness.run();
    assert!(
        harness.query_by_label_contains(state_text).is_some(),
        "phải đang xem đúng mô hình trên máy ở trạng thái {state_text}"
    );

    // Bắt cả nút đặt tên khác, như "Tải (3 GB)": khu này không có nút "tải" nào hợp lệ.
    let download_button = harness
        .query_all_by(|node| {
            node.role() == Role::Button
                && node.label().is_some_and(|label| {
                    let label = label.to_lowercase();
                    label.contains("tải") || label.contains("download")
                })
        })
        .next();
    assert!(download_button.is_none(), "không được có nút tải mô hình");

    for word in ["Tải mô hình", "Tải xuống", "Tải về"] {
        assert!(
            harness.query_all_by_label_contains(word).next().is_none(),
            "không được có điều khiển hay lời mời \"{word}\""
        );
    }
    assert!(
        !backend
            .commands
            .lock()
            .unwrap()
            .iter()
            .any(|c| matches!(c, Command::DownloadModel { .. }))
    );
}
