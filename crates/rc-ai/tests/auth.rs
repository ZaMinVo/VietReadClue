//! Tìm CLI, đăng nhập và đăng xuất. Chỉ dùng CLI giả và Terminal giả.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::{
    cell::OnceCell,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use rc_ai::{
    AiFailure, CancelFlag,
    cli::{CliEngine, CliKind, find_in},
};
use rc_contract::{ErrorKind, SignInPrompt};

const LONG: Duration = Duration::from_secs(10);

fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

/// CLI giả nhớ trạng thái đăng nhập bằng tệp `in` nằm cạnh nó.
fn fake(folder: &Path) -> PathBuf {
    let path = folder.join("thư mục có 'nháy' và cách/fake-cli");
    executable(
        &path,
        r#"
here="${0%/*}"
case "$*" in
  '--version') cat "$here/version" 2>/dev/null || echo 'codex-cli 0.180.0' ;;
  'auth status --json') if [ -f "$here/in" ]; then echo '{"loggedIn":true}'; else echo '{"loggedIn":false}'; exit 1; fi ;;
  'login status') if [ -f "$here/in" ]; then echo 'Logged in using ChatGPT'; else echo 'Not logged in'; exit 1; fi ;;
  'auth login'|'login') echo "$*" > "$here/login-args"; touch "$here/in" ;;
  'auth logout'|'logout') echo "$*" > "$here/logout-args"; rm -f "$here/in" ;;
  *) exit 9 ;;
esac"#,
    );
    path
}

/// Như `fake`; CLI Claude giả còn phải báo bản đã đo.
fn fake_for(kind: CliKind, folder: &Path) -> PathBuf {
    let path = fake(folder);
    if matches!(kind, CliKind::Claude) {
        fs::write(path.with_file_name("version"), "2.1.358 (Claude Code)\n").unwrap();
    }
    path
}

fn kind_of(result: Result<(), AiFailure>) -> ErrorKind {
    match result {
        Err(AiFailure::App(error)) => error.kind,
        other => panic!("phải là lỗi ứng dụng, nhận {other:?}"),
    }
}

#[test]
fn auth_find_checks_known_folders_only() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let system = root.path().join("system");
    let find = |kind| find_in(kind, Some(&home), &[&system]);

    assert_eq!(find(CliKind::Claude), None);

    // Thư mục và tệp không chạy được đều không phải CLI.
    fs::create_dir_all(home.join(".local/bin/claude")).unwrap();
    fs::create_dir_all(&system).unwrap();
    fs::write(system.join("claude"), "chữ").unwrap();
    assert_eq!(find(CliKind::Claude), None);

    executable(&system.join("codex"), "exit 0");
    assert_eq!(find(CliKind::Codex), Some(system.join("codex")));
    executable(&home.join(".local/bin/codex"), "exit 0");
    assert_eq!(find(CliKind::Codex), Some(home.join(".local/bin/codex")));
}

#[test]
fn auth_find_ignores_relative_home_and_folders() {
    // Cargo chạy test tại thư mục crate: CLI này có thật nhưng chỉ tới được bằng đường tương đối.
    let folder = tempfile::tempdir_in(".").unwrap();
    let name = PathBuf::from(folder.path().file_name().unwrap());
    executable(&name.join(".local/bin/claude"), "exit 0");
    executable(&name.join("claude"), "exit 0");
    assert!(name.join("claude").is_file());
    assert_eq!(find_in(CliKind::Claude, Some(&name), &[&name]), None);
}

#[test]
fn auth_sign_in_runs_vendor_login_in_terminal_and_waits_for_status() {
    for (kind, args) in [(CliKind::Claude, "auth login"), (CliKind::Codex, "login")] {
        let folder = tempfile::tempdir().unwrap();
        let cli = fake_for(kind, folder.path());
        let mut prompts = Vec::new();
        let script = OnceCell::new();
        CliEngine::new(kind, cli.clone())
            .sign_in(
                &CancelFlag::default(),
                &mut |prompt| prompts.push(prompt),
                &|file: &Path| {
                    script.set(file.to_owned()).unwrap();
                    let mode = fs::metadata(file)?.permissions().mode();
                    assert_eq!(mode & 0o777, 0o700);
                    assert!(Command::new("/bin/sh").arg(file).status()?.success());
                    Ok(())
                },
                LONG,
            )
            .unwrap();
        assert_eq!(prompts, [SignInPrompt::Terminal]);
        let ran = fs::read_to_string(cli.with_file_name("login-args")).unwrap();
        assert_eq!(ran.trim(), args);
        assert!(
            !script.get().unwrap().parent().unwrap().exists(),
            "script phải tự xóa"
        );
    }
}

#[test]
fn auth_sign_in_when_already_ready_opens_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let cli = fake_for(CliKind::Claude, folder.path());
    fs::write(cli.with_file_name("in"), "").unwrap();
    CliEngine::new(CliKind::Claude, cli)
        .sign_in(
            &CancelFlag::default(),
            &mut |_| panic!("không được hỏi"),
            &|_: &Path| panic!("không được mở Terminal"),
            LONG,
        )
        .unwrap();
}

#[test]
fn auth_sign_in_cancel_returns_within_two_seconds() {
    let folder = tempfile::tempdir().unwrap();
    let engine = CliEngine::new(CliKind::Claude, fake_for(CliKind::Claude, folder.path()));
    let cancel = CancelFlag::default();
    let other = cancel.clone();
    let mut started = None;
    let result = engine.sign_in(
        &cancel,
        &mut |_| {
            started = Some(Instant::now());
            let other = other.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(200));
                other.cancel();
            });
        },
        &|_: &Path| Ok(()),
        LONG,
    );
    assert_eq!(result, Err(AiFailure::Cancelled));
    assert!(started.unwrap().elapsed() < Duration::from_secs(2));
}

#[test]
fn auth_sign_in_gives_up_after_the_time_limit() {
    let folder = tempfile::tempdir().unwrap();
    let result = CliEngine::new(CliKind::Claude, fake_for(CliKind::Claude, folder.path())).sign_in(
        &CancelFlag::default(),
        &mut |_| {},
        &|_: &Path| Ok(()),
        Duration::from_millis(300),
    );
    assert_eq!(kind_of(result), ErrorKind::TimedOut);
}

#[test]
fn auth_sign_in_reports_a_terminal_that_will_not_open_and_leaves_no_script() {
    let folder = tempfile::tempdir().unwrap();
    let script = OnceCell::new();
    let result = CliEngine::new(CliKind::Claude, fake_for(CliKind::Claude, folder.path())).sign_in(
        &CancelFlag::default(),
        &mut |_| panic!("chưa mở được thì chưa chờ người"),
        &|file: &Path| {
            script.set(file.to_owned()).unwrap();
            Err(std::io::Error::other("no terminal"))
        },
        LONG,
    );
    assert_eq!(kind_of(result), ErrorKind::EngineCrashed);
    assert!(!script.get().unwrap().exists());
}

#[test]
fn auth_missing_or_unmeasured_cli_never_opens_a_terminal() {
    let folder = tempfile::tempdir().unwrap();
    let old = folder.path().join("old-codex");
    executable(&old, "echo 'codex-cli 0.1.0'");
    for (kind, path, expected) in [
        (
            CliKind::Claude,
            folder.path().join("absent"),
            ErrorKind::CliMissing,
        ),
        (
            CliKind::Codex,
            old,
            ErrorKind::CliUnmeasured {
                found: "0.1.0".into(),
            },
        ),
    ] {
        let result = CliEngine::new(kind, path).sign_in(
            &CancelFlag::default(),
            &mut |_| {},
            &|_: &Path| panic!("không được mở Terminal"),
            LONG,
        );
        assert_eq!(kind_of(result), expected);
    }
}

#[test]
fn auth_sign_out_runs_vendor_logout() {
    for (kind, args) in [(CliKind::Claude, "auth logout"), (CliKind::Codex, "logout")] {
        let folder = tempfile::tempdir().unwrap();
        let cli = fake_for(kind, folder.path());
        fs::write(cli.with_file_name("in"), "").unwrap();
        CliEngine::new(kind, cli.clone()).sign_out().unwrap();
        assert!(!cli.with_file_name("in").exists());
        let ran = fs::read_to_string(cli.with_file_name("logout-args")).unwrap();
        assert_eq!(ran.trim(), args);
    }
}

#[test]
fn auth_sign_out_failure_hides_the_cli_output() {
    let folder = tempfile::tempdir().unwrap();
    let cli = folder.path().join("broken");
    executable(&cli, "echo PRIVATE; echo PRIVATE >&2; exit 1");
    let error = CliEngine::new(CliKind::Claude, cli).sign_out().unwrap_err();
    assert_eq!(error.kind, ErrorKind::EngineCrashed);
    assert!(!format!("{error:?}").contains("PRIVATE"));
}
