//! Yêu cầu "Không đạt thì không phát hành": bản này không có đường tải mô hình trên máy.

use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_app::strings::engine_label;
use rc_contract::{Command, EngineId, EngineState, Event, EventBody, JobId, ReadClue, Reply};
use rc_fake::Fake;

/// Báo mô hình trên máy là "chưa tải", trạng thái dễ kéo theo nút tải nhất.
struct ModelMissing {
    inner: Fake,
    commands: Mutex<Vec<Command>>,
}

impl ReadClue for ModelMissing {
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
                        engine.state = EngineState::ModelMissing {
                            bytes: 3_000_000_000,
                        };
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

#[test]
fn adult_area_offers_no_model_download() {
    let backend = Arc::new(ModelMissing {
        inner: Fake::new(),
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
        harness
            .query_by_label_contains("Chưa tải mô hình")
            .is_some(),
        "phải đang xem đúng mô hình trên máy ở trạng thái chưa tải"
    );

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
