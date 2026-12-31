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

    // Bản đóng gói tắt khóa API: không nhận, không lưu, không chạy.
    if cfg!(feature = "disable-api-key") {
        assert_eq!(engines.state(id, &cancel), EngineState::NotInThisBuild);
        let refused = engines.set_api_key(id, "sk-test".into()).unwrap_err();
        assert_eq!(refused.kind, ErrorKind::NotInThisBuild);
        assert!(store.load().unwrap().is_none());
        assert_eq!(
            engines.engine(id).err().map(|e| e.kind),
            Some(ErrorKind::NotInThisBuild)
        );
        // Khóa còn lại từ bản trước vẫn xóa được.
        store.save("sk-old".into()).unwrap();
        assert_eq!(engines.state(id, &cancel), EngineState::NotInThisBuild);
        engines.sign_out(id).unwrap();
        assert!(store.load().unwrap().is_none());
        return;
    }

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

/// Engine bị tắt lúc đóng gói báo `NotInThisBuild`, kể cả khi thiếu CLI.
fn disabled_by_build(id: EngineId) -> bool {
    (cfg!(feature = "disable-claude-code") && id == EngineId::ClaudeCode)
        || (cfg!(feature = "disable-codex") && id == EngineId::Codex)
}

fn without_cli(id: EngineId) -> ErrorKind {
    if disabled_by_build(id) {
        ErrorKind::NotInThisBuild
    } else {
        ErrorKind::CliMissing
    }
}

#[test]
fn missing_cli_and_later_engines_are_reported_as_such() {
    let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
    let cancel = CancelFlag::default();
    let claude = if disabled_by_build(EngineId::ClaudeCode) {
        EngineState::NotInThisBuild
    } else {
        EngineState::NotInstalled
    };
    assert_eq!(engines.state(EngineId::ClaudeCode, &cancel), claude);
    assert_eq!(
        engines.state(EngineId::LocalGemma, &cancel),
        EngineState::NotInThisBuild
    );
    assert_eq!(
        engines.engine(EngineId::Codex).err().map(|e| e.kind),
        Some(without_cli(EngineId::Codex))
    );
    let set_key = engines.set_api_key(EngineId::Codex, "sk-test".into());
    assert_eq!(set_key.unwrap_err().kind, ErrorKind::NotInThisBuild);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod cli {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command as Shell;

    fn fake(folder: &Path) -> PathBuf {
        let path = folder.join("claude");
        std::fs::write(
            &path,
            r#"#!/bin/sh
here="${0%/*}"
case "$*" in
  '--version') echo '2.1.358 (Claude Code)' ;;
  'auth status --json') if [ -f "$here/in" ]; then echo '{"loggedIn":true}'; else echo '{"loggedIn":false}'; exit 1; fi ;;
  'auth login') touch "$here/in" ;;
  'auth logout') rm -f "$here/in" ;;
  *) exit 9 ;;
esac
"#,
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    #[test]
    fn cli_sign_in_and_out_through_system_engines() {
        let folder = tempfile::tempdir().unwrap();
        let path = fake(folder.path());
        let engines = SystemEngines::new(Arc::new(MemoryStore::default()), Some(path), None)
            .with_terminal(Arc::new(|script: &Path| {
                Shell::new("/bin/sh").arg(script).status().map(drop)
            }));
        let cancel = CancelFlag::default();
        let id = EngineId::ClaudeCode;
        if disabled_by_build(id) {
            // Đã đăng nhập từ bản trước: bản này không được chạy CLI để đăng xuất.
            std::fs::write(folder.path().join("in"), "").unwrap();
            assert_eq!(engines.state(id, &cancel), EngineState::NotInThisBuild);
            let failed = engines
                .sign_in(id, &cancel, &mut |_| panic!("không được hỏi"))
                .unwrap_err();
            assert!(
                matches!(failed, rc_ai::AiFailure::App(e) if e.kind == ErrorKind::NotInThisBuild)
            );
            assert_eq!(
                engines.sign_out(id).unwrap_err().kind,
                ErrorKind::NotInThisBuild
            );
            assert!(folder.path().join("in").exists());
            return;
        }
        assert_eq!(engines.state(id, &cancel), EngineState::SignedOut);

        let mut prompts = Vec::new();
        engines
            .sign_in(id, &cancel, &mut |p| prompts.push(p))
            .unwrap();
        assert_eq!(prompts, [SignInPrompt::Terminal]);
        assert_eq!(engines.state(id, &cancel), EngineState::Ready);

        engines.sign_out(id).unwrap();
        assert_eq!(engines.state(id, &cancel), EngineState::SignedOut);
    }

    #[test]
    fn cli_is_looked_up_again_until_it_is_installed() {
        let folder = tempfile::tempdir().unwrap();
        let expected = folder.path().join("claude");
        let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None).with_finder(
            Arc::new(move |_| expected.exists().then(|| expected.clone())),
        );
        let cancel = CancelFlag::default();
        let id = EngineId::ClaudeCode;
        let (before, after) = if disabled_by_build(id) {
            (EngineState::NotInThisBuild, EngineState::NotInThisBuild)
        } else {
            (EngineState::NotInstalled, EngineState::SignedOut)
        };
        assert_eq!(engines.state(id, &cancel), before);
        fake(folder.path());
        assert_eq!(engines.state(id, &cancel), after);
    }

    #[test]
    fn sign_in_without_a_cli_says_it_is_missing() {
        let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
        let cancel = CancelFlag::default();
        for id in [EngineId::ClaudeCode, EngineId::Codex] {
            let failed = engines.sign_in(id, &cancel, &mut |_| {}).unwrap_err();
            assert!(matches!(failed, rc_ai::AiFailure::App(e) if e.kind == without_cli(id)));
            assert_eq!(engines.sign_out(id).unwrap_err().kind, without_cli(id));
        }
    }
}
