//! `Engines` của app thật: khóa API trong kho khóa, CLI theo đường dẫn nơi gọi tìm được.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rc_ai::api::{ApiEngine, MODEL, usable_key};
use rc_ai::secrets::{Keychain, SecretStore};
use rc_ai::{AiFailure, CancelFlag, Engine};
use rc_contract::*;
use secrecy::ExposeSecret;

use crate::{Engines, error};

/// Mở tệp lệnh đăng nhập cho người dùng.
pub type Terminal = Arc<dyn Fn(&Path) -> io::Result<()> + Send + Sync>;

/// Tìm CLI khi nơi gọi không chỉ đường dẫn.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub type Finder = Arc<dyn Fn(rc_ai::cli::CliKind) -> Option<PathBuf> + Send + Sync>;

/// Thời gian chờ người dùng đăng nhập xong.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const SIGN_IN_LIMIT: Duration = Duration::from_secs(300);

pub struct SystemEngines {
    secrets: Arc<dyn SecretStore>,
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
    terminal: Terminal,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    finder: Option<Finder>,
}

fn open_terminal(script: &Path) -> io::Result<()> {
    if !cfg!(target_os = "macos") {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let status = std::process::Command::new("/usr/bin/open")
        .args(["-a", "Terminal"])
        .arg(script)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("open"))
    }
}

impl SystemEngines {
    /// `claude`, `codex`: đường dẫn tuyệt đối tới CLI, `None` nếu chưa cài.
    pub fn new(
        secrets: Arc<dyn SecretStore>,
        claude: Option<PathBuf>,
        codex: Option<PathBuf>,
    ) -> Self {
        Self {
            secrets,
            claude,
            codex,
            terminal: Arc::new(open_terminal),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            finder: None,
        }
    }

    pub fn with_terminal(mut self, terminal: Terminal) -> Self {
        self.terminal = terminal;
        self
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn with_finder(mut self, finder: Finder) -> Self {
        self.finder = Some(finder);
        self
    }

    /// Như `new`, với khóa API nằm trong Keychain. CLI nào là `None` thì tự tìm
    /// mỗi lần cần, nên cài xong không phải mở lại app.
    pub fn with_keychain(claude: Option<PathBuf>, codex: Option<PathBuf>) -> Self {
        let engines = Self::new(Arc::new(Keychain), claude, codex);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let engines = engines.with_finder(Arc::new(rc_ai::cli::find));
        engines
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn cli(&self, id: EngineId) -> Option<rc_ai::cli::CliEngine> {
        use rc_ai::cli::{CliEngine, CliKind};
        let (kind, path) = match id {
            EngineId::ClaudeCode => (CliKind::Claude, &self.claude),
            EngineId::Codex => (CliKind::Codex, &self.codex),
            _ => return None,
        };
        let path = path
            .clone()
            .or_else(|| self.finder.as_ref().and_then(|find| find(kind)))?;
        Some(CliEngine::new(kind, path))
    }
}

impl Engines for SystemEngines {
    fn state(&self, id: EngineId, cancel: &CancelFlag) -> EngineState {
        match id {
            EngineId::ApiKeyAnthropic => match self.secrets.load() {
                Ok(Some(_)) => EngineState::Ready,
                Ok(None) => EngineState::SignedOut,
                Err(_) => EngineState::Unknown,
            },
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            EngineId::ClaudeCode | EngineId::Codex => self
                .cli(id)
                .map_or(EngineState::NotInstalled, |cli| cli.status(cancel)),
            _ => EngineState::NotInThisBuild,
        }
    }

    fn sign_in(
        &self,
        id: EngineId,
        cancel: &CancelFlag,
        waiting: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        match id {
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            EngineId::ClaudeCode | EngineId::Codex => match self.cli(id) {
                Some(cli) => cli.sign_in(cancel, waiting, &*self.terminal, SIGN_IN_LIMIT),
                None => Err(error(ErrorKind::CliMissing).into()),
            },
            // Khóa API đi qua `set_api_key`.
            _ => Err(error(ErrorKind::NotInThisBuild).into()),
        }
    }

    fn sign_out(&self, id: EngineId) -> Result<(), AppError> {
        match id {
            EngineId::ApiKeyAnthropic => self.secrets.delete(),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            EngineId::ClaudeCode | EngineId::Codex => match self.cli(id) {
                Some(cli) => cli.sign_out(),
                None => Err(error(ErrorKind::CliMissing)),
            },
            _ => Err(error(ErrorKind::NotInThisBuild)),
        }
    }

    fn set_api_key(&self, id: EngineId, key: SecretString) -> Result<(), AppError> {
        if id != EngineId::ApiKeyAnthropic {
            return Err(error(ErrorKind::NotInThisBuild));
        }
        let key = key.expose_secret().trim();
        if !usable_key(key) {
            return Err(error(ErrorKind::NotSignedIn));
        }
        self.secrets.save(key.into())
    }

    fn engine(&self, id: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        match id {
            EngineId::ApiKeyAnthropic => Ok((
                Arc::new(ApiEngine::new(self.secrets.clone())),
                Some(MODEL.into()),
            )),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            EngineId::ClaudeCode | EngineId::Codex => match self.cli(id) {
                Some(cli) => Ok((Arc::new(cli), None)),
                None => Err(error(ErrorKind::CliMissing)),
            },
            _ => Err(error(ErrorKind::NotInThisBuild)),
        }
    }
}
