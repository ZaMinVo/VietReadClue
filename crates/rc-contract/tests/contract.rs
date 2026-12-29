use std::sync::Arc;

use rc_contract::*;

struct Nothing;

impl ReadClue for Nothing {
    fn submit(&self, _: Command) -> JobId {
        JobId(1)
    }
    fn cancel(&self, _: JobId) {}
    fn drain_events(&self) -> Vec<Event> {
        Vec::new()
    }
    fn set_waker(&self, _: Arc<dyn Fn() + Send + Sync>) {}
}

#[test]
fn trait_is_usable_as_shared_object_across_threads() {
    let app: Arc<dyn ReadClue> = Arc::new(Nothing);
    let job = std::thread::spawn(move || app.submit(Command::ListSets))
        .join()
        .unwrap();
    assert_eq!(job, JobId(1));
    assert_eq!(CONTRACT_VERSION, 1);
}

#[test]
fn api_key_never_appears_in_debug_output() {
    let cmd = Command::SetApiKey {
        engine: EngineId::ApiKeyAnthropic,
        key: SecretString::from("sk-canary-123456"),
    };
    let shown = format!("{cmd:?} {:?}", cmd.clone());
    assert!(!shown.contains("canary"), "{shown}");
}

#[test]
fn app_error_is_a_std_error() {
    let e = AppError {
        kind: ErrorKind::Offline,
        retryable: true,
    };
    let e: &dyn std::error::Error = &e;
    assert_eq!(e.to_string(), "Offline");
}
