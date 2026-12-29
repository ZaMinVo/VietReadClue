//! Kho khóa API: Keychain của hệ điều hành, hoặc bộ nhớ cho test.

use std::sync::{Mutex, PoisonError};

use rc_contract::{AppError, ErrorKind, SecretString};
use secrecy::ExposeSecret;

/// Nơi giữ đúng một khóa API Anthropic. Lỗi trả về không mang khóa.
pub trait SecretStore: Send + Sync {
    fn load(&self) -> Result<Option<SecretString>, AppError>;
    fn save(&self, key: SecretString) -> Result<(), AppError>;
    /// Không có khóa để xóa cũng là thành công.
    fn delete(&self) -> Result<(), AppError>;
}

/// Keychain (macOS), Credential Manager (Windows). Không dùng trong test.
pub struct Keychain;

impl Keychain {
    fn entry() -> Result<keyring::v1::Entry, AppError> {
        keyring::v1::Entry::new("ReadClue", "anthropic-api-key").map_err(store_error)
    }
}

/// Bỏ nội dung lỗi của thư viện: có loại mang theo dữ liệu đã đọc.
fn store_error(error: keyring::v1::Error) -> AppError {
    let kind = match error {
        keyring::v1::Error::NoStorageAccess(_) => ErrorKind::PermissionDenied,
        _ => ErrorKind::Storage,
    };
    AppError {
        kind,
        retryable: false,
    }
}

impl SecretStore for Keychain {
    fn load(&self) -> Result<Option<SecretString>, AppError> {
        match Self::entry()?.get_password() {
            Ok(key) => Ok(Some(key.into())),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(error) => Err(store_error(error)),
        }
    }

    fn save(&self, key: SecretString) -> Result<(), AppError> {
        Self::entry()?
            .set_password(key.expose_secret())
            .map_err(store_error)
    }

    fn delete(&self) -> Result<(), AppError> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
            Err(error) => Err(store_error(error)),
        }
    }
}

/// Mất khi đóng tiến trình.
#[derive(Default)]
pub struct MemoryStore(Mutex<Option<SecretString>>);

impl SecretStore for MemoryStore {
    fn load(&self) -> Result<Option<SecretString>, AppError> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn save(&self, key: SecretString) -> Result<(), AppError> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(key);
        Ok(())
    }

    fn delete(&self) -> Result<(), AppError> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    // Không test nào ở đây tạo `Keychain` rồi gọi tới: kho khóa thật không bị đụng.
    #[test]
    fn secrets_memory_store_saves_replaces_and_deletes() {
        let store = MemoryStore::default();
        assert!(store.load().unwrap().is_none());
        store.save("sk-một".into()).unwrap();
        store.save("sk-hai".into()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose_secret(), "sk-hai");
        store.delete().unwrap();
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn secrets_debug_output_does_not_show_the_key() {
        let store = MemoryStore::default();
        store.save("sk-bi-mat".into()).unwrap();
        assert!(!format!("{:?}", store.load().unwrap()).contains("bi-mat"));
    }
}
