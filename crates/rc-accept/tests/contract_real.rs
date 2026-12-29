//! `contract_real`: `rc-service` thật (SQLite trong thư mục tạm, engine kịch bản)
//! qua bộ test hợp đồng.

#[path = "../../rc-service/tests/support/mod.rs"]
mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use rc_accept::contract::{Factory, Subject, check};
use rc_contract::*;
use support::{Clock, FakeEngines};

struct Real {
    service: Arc<rc_service::Service>,
    engines: Arc<FakeEngines>,
    _dir: tempfile::TempDir,
}

impl Subject for Real {
    fn app(&self) -> Arc<dyn ReadClue> {
        self.service.clone()
    }

    fn engine(&self) -> EngineId {
        EngineId::ClaudeCode
    }

    fn submit_held(&self, cmd: Command) -> JobId {
        self.engines.hold_next.store(true, Ordering::SeqCst);
        let job = self.service.submit(cmd);
        // Chờ service lấy engine bị giữ, để job sau không nhận nhầm.
        let start = std::time::Instant::now();
        while self.engines.hold_next.load(Ordering::SeqCst)
            && start.elapsed() < std::time::Duration::from_millis(400)
        {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        job
    }
}

#[test]
fn contract_real() {
    let factory: Factory = Arc::new(|| {
        let dir = tempfile::tempdir().unwrap();
        let engines = Arc::new(FakeEngines::default());
        let service = rc_service::Service::open_with(
            &dir.path().join("readclue.db"),
            engines.clone(),
            Arc::new(|| Clock::new().today()),
        )
        .unwrap();
        Box::new(Real {
            service: Arc::new(service),
            engines,
            _dir: dir,
        })
    });
    assert_eq!(check(factory), []);
}
