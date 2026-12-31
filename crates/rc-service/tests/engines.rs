//! Nguồn AI của bộ câu hỏi và trạng thái engine qua `rc-contract`. Chỉ CLI giả,
//! kho khóa trong bộ nhớ.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rc_ai::CancelFlag;
use rc_ai::secrets::{MemoryStore, SecretStore};
use rc_contract::*;
use rc_service::{Engines, Service, SystemEngines};
use support::{App, Clock};

fn practice(app: &App, set: SetId) -> Vec<QuestionView> {
    match app.done(Command::StartPractice { set }) {
        Reply::Session(session) => session.questions,
        other => panic!("{other:?}"),
    }
}

#[test]
fn bundled_sets_and_their_questions_say_they_are_ai_written() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::shipped(&dir.path().join("t.db"), Clock::new());
    let sets = app.sets();
    assert!(!sets.is_empty());
    assert!(sets.iter().all(|s| s.ai_generated));
    assert!(practice(&app, sets[0].id).iter().all(|q| q.ai_generated));
}

#[test]
fn a_database_row_without_an_engine_still_reads_as_not_ai() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    drop(App::shipped(&db, Clock::new()));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("UPDATE question_set SET engine = NULL, model = NULL", [])
        .unwrap();
    let app = App::shipped(&db, Clock::new());
    let sets = app.sets();
    assert!(!sets.is_empty());
    assert!(sets.iter().all(|s| !s.ai_generated));
    assert!(practice(&app, sets[0].id).iter().all(|q| !q.ai_generated));
}

fn script(folder: &Path, name: &str, body: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

/// Hai CLI giả đã đăng nhập; Codex khác bản đã đo.
fn clis(folder: &Path) -> (PathBuf, PathBuf) {
    let claude = script(
        folder,
        "claude",
        r#"case "$*" in
  '--version') echo '2.1.358 (Claude Code)' ;;
  'auth status --json') echo '{"loggedIn":true}' ;;
  *) touch "${0%/*}/ran"; exit 9 ;;
esac"#,
    );
    let codex = script(
        folder,
        "codex",
        r#"case "$*" in
  '--version') echo 'codex-cli 0.181.0' ;;
  *) touch "${0%/*}/ran"; exit 9 ;;
esac"#,
    );
    (claude, codex)
}

fn run(service: &Service, command: Command) -> EventBody {
    let job = service.submit(command);
    let start = Instant::now();
    loop {
        for event in service.drain_events() {
            if event.job == job && !matches!(event.body, EventBody::Progress(_)) {
                return event.body;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(20), "việc không xong");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn adult_service(db: &Path, engines: SystemEngines) -> Service {
    let service = Service::open(db, Arc::new(engines)).unwrap();
    let entered = run(
        &service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );
    assert_eq!(entered, EventBody::Done(Reply::Unit));
    service
}

fn listed(service: &Service, id: EngineId) -> EngineStatus {
    match run(service, Command::ListEngines) {
        EventBody::Done(Reply::Engines(all)) => all.into_iter().find(|e| e.id == id).unwrap(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn engine_list_carries_cli_path_version_and_the_real_reason() {
    let dir = tempfile::tempdir().unwrap();
    let (claude, codex) = clis(dir.path());
    let engines = SystemEngines::new(
        Arc::new(MemoryStore::default()),
        Some(claude.clone()),
        Some(codex.clone()),
    );
    let service = adult_service(&dir.path().join("t.db"), engines);

    // Engine bị tắt lúc đóng gói: không báo CLI, dù máy có cài.
    let status = listed(&service, EngineId::ClaudeCode);
    if cfg!(feature = "disable-claude-code") {
        assert_eq!(status.state, EngineState::NotInThisBuild);
        assert_eq!(status.cli, None);
    } else {
        assert_eq!(status.state, EngineState::Ready);
        assert_eq!(
            status.cli,
            Some(CliInfo {
                path: claude,
                version: Some("2.1.358".into())
            })
        );
    }
    let status = listed(&service, EngineId::Codex);
    if cfg!(feature = "disable-codex") {
        assert_eq!(status.state, EngineState::NotInThisBuild);
        assert_eq!(status.cli, None);
    } else {
        assert_eq!(status.state, EngineState::CliUnmeasured);
        assert_eq!(
            status.cli,
            Some(CliInfo {
                path: codex,
                version: Some("0.181.0".into())
            })
        );
    }
    assert_eq!(listed(&service, EngineId::ApiKeyAnthropic).cli, None);

    let document = match run(&service, Command::ListDocuments) {
        EventBody::Done(Reply::Documents(all)) => all[0].id,
        other => panic!("{other:?}"),
    };
    let generated = run(
        &service,
        Command::GenerateQuiz {
            document,
            engine: EngineId::Codex,
            level: Level::NhanBiet,
        },
    );
    let refused = if cfg!(feature = "disable-codex") {
        ErrorKind::NotInThisBuild
    } else {
        ErrorKind::CliUnmeasured {
            found: "0.181.0".into(),
        }
    };
    assert!(matches!(generated, EventBody::Failed(e) if e.kind == refused));
    assert!(!dir.path().join("ran").exists());
}

#[test]
fn a_disabled_engine_is_never_run() {
    let dir = tempfile::tempdir().unwrap();
    let (claude, codex) = clis(dir.path());
    let store = Arc::new(MemoryStore::default());
    store.save("sk-test".into()).unwrap();
    let off = [
        EngineId::ClaudeCode,
        EngineId::Codex,
        EngineId::ApiKeyAnthropic,
    ];
    let engines = SystemEngines::new(store.clone(), Some(claude), Some(codex)).with_disabled(&off);
    let cancel = CancelFlag::default();
    for id in off {
        assert_eq!(engines.state(id, &cancel), EngineState::NotInThisBuild);
        assert_eq!(engines.status(id, &cancel).1, None);
        let not_here = Some(ErrorKind::NotInThisBuild);
        assert_eq!(engines.engine(id).err().map(|e| e.kind), not_here);
        let signed_in = engines.sign_in(id, &cancel, &mut |_| panic!("không được hỏi"));
        assert!(matches!(
            signed_in,
            Err(rc_ai::AiFailure::App(e)) if e.kind == ErrorKind::NotInThisBuild
        ));
        let set_key = engines.set_api_key(id, "sk-other".into());
        assert_eq!(set_key.unwrap_err().kind, ErrorKind::NotInThisBuild);
    }
    assert!(!dir.path().join("ran").exists());
    // Khóa lưu từ bản trước vẫn phải xóa được.
    engines.sign_out(EngineId::ApiKeyAnthropic).unwrap();
    assert!(store.load().unwrap().is_none());
}

/// Công tắc lúc đóng gói: `--features rc-service/disable-…`.
#[test]
fn build_features_switch_engines_off() {
    let engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
    let cancel = CancelFlag::default();
    for (off, id) in [
        (cfg!(feature = "disable-claude-code"), EngineId::ClaudeCode),
        (cfg!(feature = "disable-codex"), EngineId::Codex),
        (cfg!(feature = "disable-api-key"), EngineId::ApiKeyAnthropic),
    ] {
        let state = engines.state(id, &cancel);
        assert_eq!(state == EngineState::NotInThisBuild, off, "{id:?}");
    }
}

struct TooOld;

impl Engines for TooOld {
    fn state(&self, _: EngineId, _: &CancelFlag) -> EngineState {
        EngineState::CliTooOld
    }

    fn status(&self, id: EngineId, cancel: &CancelFlag) -> (EngineState, Option<CliInfo>) {
        let cli = CliInfo {
            path: "/usr/local/bin/claude".into(),
            version: Some("2.0.9".into()),
        };
        (self.state(id, cancel), Some(cli))
    }

    fn sign_in(
        &self,
        _: EngineId,
        _: &CancelFlag,
        _: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), rc_ai::AiFailure> {
        unreachable!()
    }

    fn sign_out(&self, _: EngineId) -> Result<(), AppError> {
        unreachable!()
    }

    fn set_api_key(&self, _: EngineId, _: SecretString) -> Result<(), AppError> {
        unreachable!()
    }

    fn engine(&self, _: EngineId) -> Result<(Arc<dyn rc_ai::Engine>, Option<String>), AppError> {
        panic!("CLI quá cũ thì không được chạy")
    }
}

#[test]
fn generating_with_a_cli_that_is_too_old_says_so() {
    let dir = tempfile::tempdir().unwrap();
    drop(App::shipped(&dir.path().join("t.db"), Clock::new()));
    let service = Service::open(&dir.path().join("t.db"), Arc::new(TooOld)).unwrap();
    run(
        &service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );
    let document = match run(&service, Command::ListDocuments) {
        EventBody::Done(Reply::Documents(all)) => all[0].id,
        other => panic!("{other:?}"),
    };
    let generated = run(
        &service,
        Command::GenerateQuiz {
            document,
            engine: EngineId::ClaudeCode,
            level: Level::NhanBiet,
        },
    );
    let EventBody::Failed(failed) = generated else {
        panic!("{generated:?}")
    };
    let found = "2.0.9".into();
    assert_eq!(failed.kind, ErrorKind::CliTooOld { found });
}
