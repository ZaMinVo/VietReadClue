//! `SystemEngines` với kho khóa trong bộ nhớ: không chạm Keychain, không gọi mạng.

use std::sync::Arc;

use rc_ai::CancelFlag;
use rc_ai::secrets::{MemoryStore, SecretStore};
use rc_contract::*;
use rc_service::{Engines, SystemEngines};

#[test]
fn api_key_engine_follows_the_stored_key() {
    let store = Arc::new(MemoryStore::default());
    let engines = SystemEngines::new(store.clone(), None, None);
    let cancel = CancelFlag::default();
    let id = EngineId::ApiKeyAnthropic;
    assert_eq!(engines.state(id, &cancel), EngineState::SignedOut);

    let refused = engines.set_api_key(id, "  ".into()).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotSignedIn);
    assert!(store.load().unwrap().is_none());

    // Khoảng trắng thừa khi dán không thuộc về khóa.
    engines.set_api_key(id, " sk-test\n".into()).unwrap();
    assert_eq!(engines.state(id, &cancel), EngineState::Ready);
    let (_, model) = engines.engine(id).unwrap();
    assert_eq!(model.as_deref(), Some(rc_ai::api::MODEL));

    engines.sign_out(id).unwrap();
    assert!(store.load().unwrap().is_none());
}

#[test]
fn missing_cli_and_later_engines_are_reported_as_such() {
    let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
    let cancel = CancelFlag::default();
    assert_eq!(
        engines.state(EngineId::ClaudeCode, &cancel),
        EngineState::NotInstalled
    );
    assert_eq!(
        engines.state(EngineId::LocalGemma, &cancel),
        EngineState::NotInThisBuild
    );
    assert_eq!(
        engines.engine(EngineId::Codex).err().map(|e| e.kind),
        Some(ErrorKind::CliMissing)
    );
    let set_key = engines.set_api_key(EngineId::Codex, "sk-test".into());
    assert_eq!(set_key.unwrap_err().kind, ErrorKind::NotInThisBuild);
}
