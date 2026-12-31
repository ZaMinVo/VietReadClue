use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Seek, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use rc_contract::ErrorKind;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

use crate::{AiFailure, CancelFlag, failure};

const OUTPUT_LIMIT: u64 = 4 * 1024 * 1024;
const POLL: Duration = Duration::from_millis(10);

pub(super) struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub(super) fn run(
    executable: &Path,
    args: &[&str],
    input: &str,
    cancel: &CancelFlag,
    deadline: Instant,
    work: Option<&Path>,
    codex_home: Option<&Path>,
) -> Result<Output, AiFailure> {
    let check = || {
        if cancel.is_cancelled() {
            Err(AiFailure::Cancelled)
        } else if Instant::now() >= deadline {
            Err(failure(ErrorKind::TimedOut, true))
        } else {
            Ok(())
        }
    };
    check()?;
    if !executable.is_absolute() {
        return Err(failure(ErrorKind::CliMissing, false));
    }

    let directory = if work.is_none() {
        Some(tempfile::tempdir().map_err(storage)?)
    } else {
        None
    };
    let cwd = work
        .or_else(|| directory.as_ref().map(tempfile::TempDir::path))
        .expect("a private working directory");
    // Không có tên tệp để lại trên đĩa. Tệp riêng cũng tránh chặn pipe khi CLI
    // in nhiều dữ liệu hoặc cháu thừa kế stdout và giữ nó mở.
    let mut stdin = tempfile::tempfile().map_err(storage)?;
    stdin.write_all(input.as_bytes()).map_err(storage)?;
    stdin.rewind().map_err(storage)?;
    let stdout = tempfile::tempfile().map_err(storage)?;
    let stderr = tempfile::tempfile().map_err(storage)?;

    let mut command = Command::new(executable);
    command
        .env_clear()
        .env("PATH", search_path(executable))
        .env("LANG", "en_US.UTF-8")
        // Claude Code: không tự đính kèm file hay ngữ cảnh máy vào lời nhắc.
        .env("CLAUDE_CODE_DISABLE_ATTACHMENTS", "1");
    for name in ["HOME", "USER", "LOGNAME", "TMPDIR"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    if let Some(home) = codex_home {
        command.env("CODEX_HOME", home);
    }
    command
        .current_dir(cwd)
        .process_group(0)
        .args(args)
        .stdin(stdin)
        .stdout(stdout.try_clone().map_err(storage)?)
        .stderr(stderr.try_clone().map_err(storage)?);

    check()?;
    let child = OwnedGroup(command.spawn().map_err(|err| match err.kind() {
        io::ErrorKind::NotFound => failure(ErrorKind::CliMissing, false),
        io::ErrorKind::PermissionDenied => failure(ErrorKind::PermissionDenied, false),
        _ => failure(ErrorKind::EngineCrashed, true),
    })?);
    let success = loop {
        check()?;
        if stdout.metadata().map_err(storage)?.len() > OUTPUT_LIMIT
            || stderr.metadata().map_err(storage)?.len() > OUTPUT_LIMIT
        {
            return Err(failure(ErrorKind::BadModelOutput, true));
        }
        // Quan sát thoát mà chưa thu PID, giữ PGID thuộc nhóm ta cho tới khi dọn xong.
        if let Some(status) = waitid(
            WaitId::Pid(Pid::from_child(&child.0)),
            WaitIdOptions::NOHANG | WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        )
        .map_err(|_| failure(ErrorKind::EngineCrashed, true))?
        {
            break status.exit_status() == Some(0);
        }
        thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())));
    };
    drop(child);
    check()?;
    Ok(Output {
        success,
        stdout: read(stdout)?,
        stderr: read(stderr)?,
    })
}

/// CLI cài qua npm chạy bằng `node` nằm cạnh nó.
fn search_path(executable: &Path) -> OsString {
    let mut path = OsString::from("/usr/bin:/bin:/opt/homebrew/bin");
    if let Some(folder) = executable.parent() {
        path.push(":");
        path.push(folder);
    }
    path
}

struct OwnedGroup(Child);

impl Drop for OwnedGroup {
    fn drop(&mut self) {
        // PGID do process_group(0) tạo là PID của chính tiến trình ta vừa mở.
        let _ = kill_process_group(Pid::from_child(&self.0), Signal::KILL);
        let _ = self.0.wait();
    }
}

fn read(mut file: File) -> Result<String, AiFailure> {
    file.rewind().map_err(storage)?;
    let mut data = Vec::new();
    file.take(OUTPUT_LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(storage)?;
    if data.len() as u64 > OUTPUT_LIMIT {
        return Err(failure(ErrorKind::BadModelOutput, true));
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

fn storage(_: io::Error) -> AiFailure {
    failure(ErrorKind::Storage, true)
}
