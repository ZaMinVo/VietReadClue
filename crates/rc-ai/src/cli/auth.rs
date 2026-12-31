//! Đăng nhập và đăng xuất bằng lệnh của chính hãng. Đăng nhập chạy trong Terminal,
//! nên app không thấy mật khẩu hay token; app chỉ hỏi lại trạng thái.

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use rc_contract::{AppError, EngineState, ErrorKind, SignInPrompt};

use super::{CliEngine, CliKind, deadline, process::run};
use crate::{AiFailure, CancelFlag, failure};

const CHECK_EVERY: Duration = Duration::from_secs(2);
const SLICE: Duration = Duration::from_millis(50);

impl CliEngine {
    /// Chặn cho tới khi CLI báo đã đăng nhập, bị hủy, hoặc quá `limit`.
    /// `open` mở tệp lệnh trong Terminal; cửa sổ đó thuộc về người dùng nên
    /// hủy chỉ dừng việc chờ.
    pub fn sign_in(
        &self,
        cancel: &CancelFlag,
        waiting: &mut dyn FnMut(SignInPrompt),
        open: &dyn Fn(&Path) -> io::Result<()>,
        limit: Duration,
    ) -> Result<(), AiFailure> {
        let (state, version) = self.inspect(cancel);
        if cancel.is_cancelled() {
            return Err(AiFailure::Cancelled);
        }
        match state {
            EngineState::Ready => return Ok(()),
            EngineState::NotInstalled => return Err(failure(ErrorKind::CliMissing, false)),
            EngineState::NotInThisBuild => return Err(failure(ErrorKind::NotInThisBuild, false)),
            EngineState::CliTooOld => {
                let found = version.unwrap_or_default();
                return Err(failure(ErrorKind::CliTooOld { found }, false));
            }
            EngineState::CliUnmeasured => {
                let found = version.unwrap_or_default();
                return Err(failure(ErrorKind::CliUnmeasured { found }, false));
            }
            _ => {}
        }

        let end = deadline(limit);
        let storage = |_: io::Error| failure(ErrorKind::Storage, true);
        // Thư mục riêng 0700; bị xóa ngay nếu không mở được Terminal.
        let folder = tempfile::Builder::new()
            .prefix("readclue-sign-in-")
            .tempdir()
            .map_err(storage)?;
        let script = folder.path().join("sign-in.command");
        fs::write(&script, self.login_script()?).map_err(storage)?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).map_err(storage)?;
        open(&script).map_err(|_| failure(ErrorKind::EngineCrashed, true))?;
        // Từ đây tệp lệnh tự xóa khi Terminal chạy nó.
        let _ = folder.keep();
        waiting(SignInPrompt::Terminal);

        loop {
            let ready = self.status(cancel) == EngineState::Ready;
            if cancel.is_cancelled() {
                return Err(AiFailure::Cancelled);
            }
            if ready {
                return Ok(());
            }
            let next = Instant::now() + CHECK_EVERY;
            while Instant::now() < next {
                if cancel.is_cancelled() {
                    return Err(AiFailure::Cancelled);
                }
                if Instant::now() >= end {
                    return Err(failure(ErrorKind::TimedOut, true));
                }
                thread::sleep(SLICE);
            }
        }
    }

    /// Đăng xuất là đăng xuất CLI trên cả máy, không riêng app này.
    pub fn sign_out(&self) -> Result<(), AppError> {
        let args: &[&str] = match self.kind {
            CliKind::Claude => &["auth", "logout"],
            CliKind::Codex => &["logout"],
        };
        let end = deadline(Duration::from_secs(15));
        let output = run(
            &self.path,
            args,
            "",
            &CancelFlag::default(),
            end,
            None,
            None,
        );
        match output {
            Ok(output) if output.success => Ok(()),
            Err(AiFailure::App(error)) => Err(error),
            _ => Err(AppError {
                kind: ErrorKind::EngineCrashed,
                retryable: true,
            }),
        }
    }

    fn login_script(&self) -> Result<String, AiFailure> {
        let quote = |path: &Path| {
            path.to_str()
                .map(|text| format!("'{}'", text.replace('\'', r"'\''")))
                .ok_or_else(|| failure(ErrorKind::Storage, false))
        };
        let folder = self
            .path
            .parent()
            .ok_or_else(|| failure(ErrorKind::CliMissing, false))?;
        let args = match self.kind {
            CliKind::Claude => "auth login",
            CliKind::Codex => "login",
        };
        Ok(format!(
            "#!/bin/sh\nrm -f -- \"$0\"\nrmdir -- \"${{0%/*}}\" 2>/dev/null\n\
             PATH={}:\"$PATH\"\nexport PATH\nexec {} {args}\n",
            quote(folder)?,
            quote(&self.path)?,
        ))
    }
}
