//! `Engines` của app thật: khóa API trong kho khóa, CLI theo đường dẫn nơi gọi tìm được.

use std::path::PathBuf;
use std::sync::Arc;

use rc_ai::api::{ApiEngine, MODEL, usable_key};
use rc_ai::secrets::{Keychain, SecretStore};
use rc_ai::{AiFailure, CancelFlag, Engine};
use rc_contract::*;
use secrecy::ExposeSecret;

use crate::{Engines, error};

pub struct SystemEngines {
    secrets: Arc<dyn SecretStore>,
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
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
        }
    }

    /// Như `new`, với khóa API nằm trong Keychain.
    pub fn with_keychain(claude: Option<PathBuf>, codex: Option<PathBuf>) -> Self {
        Self::new(Arc::new(Keychain), claude, codex)
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn cli(&self, id: EngineId) -> Option<rc_ai::cli::CliEngine> {
        use rc_ai::cli::{CliEngine, CliKind};
        let (kind, path) = match id {
            EngineId::ClaudeCode => (CliKind::Claude, &self.claude),
            EngineId::Codex => (CliKind::Codex, &self.codex),
            _ => return None,
        };
        Some(CliEngine::new(kind, path.clone()?))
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

    /// Đăng nhập CLI qua Terminal chưa làm.
    fn sign_in(
        &self,
        _: EngineId,
        _: &CancelFlag,
        _: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        Err(error(ErrorKind::NotInThisBuild).into())
    }

    fn sign_out(&self, id: EngineId) -> Result<(), AppError> {
        match id {
            EngineId::ApiKeyAnthropic => self.secrets.delete(),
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
