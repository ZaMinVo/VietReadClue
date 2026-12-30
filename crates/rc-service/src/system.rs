//! `Engines` của app thật: khóa API trong kho khóa, CLI theo đường dẫn nơi gọi tìm được.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rc_ai::api::{ApiEngine, MODEL, usable_key};
use rc_ai::secrets::{Keychain, SecretStore};
use rc_ai::{AiFailure, AiRequest, CancelFlag, Engine};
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
    disabled: Vec<EngineId>,
    key: Arc<Mutex<KeyCheck>>,
}

/// Hãng đã trả lời gì về khóa đang lưu. Chỉ giữ trong bộ nhớ.
#[derive(Default)]
struct KeyCheck {
    /// Tăng mỗi lần đổi khóa, để việc đang dùng khóa cũ không đánh dấu khóa mới.
    generation: u64,
    refused: bool,
}

impl KeyCheck {
    fn replaced(&mut self) {
        self.generation += 1;
        self.refused = false;
    }
}

fn lock(key: &Mutex<KeyCheck>) -> MutexGuard<'_, KeyCheck> {
    key.lock().unwrap_or_else(PoisonError::into_inner)
}

struct WatchKey {
    engine: Arc<dyn Engine>,
    key: Arc<Mutex<KeyCheck>>,
    generation: u64,
}

impl Engine for WatchKey {
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let result = self.engine.complete(req, cancel);
        if let Err(AiFailure::App(error)) = &result
            && error.kind == ErrorKind::NotSignedIn
        {
            let mut key = lock(&self.key);
            if key.generation == self.generation {
                key.refused = true;
            }
        }
        result
    }

    fn answered_by(&self) -> Option<String> {
        self.engine.answered_by()
    }
}

/// Engine bị tắt lúc đóng gói (ADR-0003).
fn disabled_by_build() -> Vec<EngineId> {
    [
        (cfg!(feature = "disable-claude-code"), EngineId::ClaudeCode),
        (cfg!(feature = "disable-codex"), EngineId::Codex),
        (cfg!(feature = "disable-api-key"), EngineId::ApiKeyAnthropic),
    ]
    .into_iter()
    .filter_map(|(off, id)| off.then_some(id))
    .collect()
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
            disabled: disabled_by_build(),
            key: Arc::default(),
        }
    }

    pub fn with_terminal(mut self, terminal: Terminal) -> Self {
        self.terminal = terminal;
        self
    }

    /// Tắt thêm engine. Engine bị tắt không được tìm hay chạy.
    pub fn with_disabled(mut self, engines: &[EngineId]) -> Self {
        self.disabled.extend_from_slice(engines);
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

    /// Hãng từ chối khóa thì trạng thái thôi báo sẵn sàng.
    fn watch_key(&self, engine: Arc<dyn Engine>) -> Arc<dyn Engine> {
        Arc::new(WatchKey {
            engine,
            key: self.key.clone(),
            generation: lock(&self.key).generation,
        })
    }

    fn allowed(&self, id: EngineId) -> Result<(), AppError> {
        if self.disabled.contains(&id) {
            return Err(error(ErrorKind::NotInThisBuild));
        }
        Ok(())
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
        if self.disabled.contains(&id) {
            return EngineState::NotInThisBuild;
        }
        match id {
            EngineId::ApiKeyAnthropic => match self.secrets.load() {
                Ok(Some(_)) if lock(&self.key).refused => EngineState::SignedOut,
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

    fn status(&self, id: EngineId, cancel: &CancelFlag) -> (EngineState, Option<CliInfo>) {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if matches!(id, EngineId::ClaudeCode | EngineId::Codex) && !self.disabled.contains(&id) {
            let Some(cli) = self.cli(id) else {
                return (EngineState::NotInstalled, None);
            };
            let (state, version) = cli.inspect(cancel);
            let info = (state != EngineState::NotInstalled).then(|| CliInfo {
                path: cli.path().to_path_buf(),
                version,
            });
            return (state, info);
        }
        (self.state(id, cancel), None)
    }

    fn sign_in(
        &self,
        id: EngineId,
        cancel: &CancelFlag,
        waiting: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        self.allowed(id)?;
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
        // Khóa lưu từ bản trước vẫn xóa được dù engine đã tắt.
        if id == EngineId::ApiKeyAnthropic {
            self.secrets.delete()?;
            lock(&self.key).replaced();
            return Ok(());
        }
        self.allowed(id)?;
        match id {
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            EngineId::ClaudeCode | EngineId::Codex => match self.cli(id) {
                Some(cli) => cli.sign_out(),
                None => Err(error(ErrorKind::CliMissing)),
            },
            _ => Err(error(ErrorKind::NotInThisBuild)),
        }
    }

    fn set_api_key(&self, id: EngineId, key: SecretString) -> Result<(), AppError> {
        self.allowed(id)?;
        if id != EngineId::ApiKeyAnthropic {
            return Err(error(ErrorKind::NotInThisBuild));
        }
        let key = key.expose_secret().trim();
        if !usable_key(key) {
            return Err(error(ErrorKind::NotSignedIn));
        }
        self.secrets.save(key.into())?;
        lock(&self.key).replaced();
        Ok(())
    }

    fn engine(&self, id: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        self.allowed(id)?;
        match id {
            EngineId::ApiKeyAnthropic => Ok((
                self.watch_key(Arc::new(ApiEngine::new(self.secrets.clone()))),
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

#[cfg(test)]
mod tests {
    use rc_ai::secrets::MemoryStore;

    use super::*;

    /// Đóng vai hãng: trả lỗi cho trước, không gọi mạng.
    struct Vendor(ErrorKind);

    impl Engine for Vendor {
        fn complete(&self, _: &AiRequest, _: &CancelFlag) -> Result<String, AiFailure> {
            Err(error(self.0.clone()).into())
        }
    }

    const KEY: EngineId = EngineId::ApiKeyAnthropic;

    fn with_key() -> SystemEngines {
        let mut engines = SystemEngines::new(Arc::new(MemoryStore::default()), None, None);
        // Các test này kiểm việc theo dõi khóa, không kiểm công tắc đóng gói.
        engines.disabled.clear();
        engines.set_api_key(KEY, "sk-test".into()).unwrap();
        engines
    }

    fn call(engine: &dyn Engine) {
        let request = AiRequest {
            instructions: String::new(),
            passage: String::new(),
            schema: "{}",
            timeout: Duration::from_secs(1),
        };
        assert!(engine.complete(&request, &CancelFlag::default()).is_err());
    }

    fn state(engines: &SystemEngines) -> EngineState {
        engines.state(KEY, &CancelFlag::default())
    }

    #[test]
    fn a_key_the_vendor_refuses_is_no_longer_ready() {
        let engines = with_key();
        call(&*engines.watch_key(Arc::new(Vendor(ErrorKind::NotSignedIn))));
        assert_eq!(state(&engines), EngineState::SignedOut);
    }

    #[test]
    fn other_failures_leave_the_key_ready() {
        let engines = with_key();
        call(&*engines.watch_key(Arc::new(Vendor(ErrorKind::Offline))));
        assert_eq!(state(&engines), EngineState::Ready);
    }

    #[test]
    fn a_new_key_is_ready_again_even_if_the_old_one_is_refused_late() {
        let engines = with_key();
        let old = engines.watch_key(Arc::new(Vendor(ErrorKind::NotSignedIn)));
        call(&*old);
        engines.set_api_key(KEY, "sk-new".into()).unwrap();
        assert_eq!(state(&engines), EngineState::Ready);
        // Việc dùng khóa cũ báo về sau khi đã đổi khóa.
        call(&*old);
        assert_eq!(state(&engines), EngineState::Ready);
    }
}
