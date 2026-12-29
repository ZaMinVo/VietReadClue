//! Ghép giao diện với lõi thật, tạo file chạy.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use rc_service::{Service, SystemEngines};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ReadClue: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let home = home_dir(std::env::var_os("HOME"))
        .ok_or("không xác định được thư mục người dùng (HOME)")?;
    let dir = home.join("Library/Application Support/ReadClue");
    create_private_dir(&dir).map_err(|e| format!("không tạo được thư mục dữ liệu: {e}"))?;
    let engines = SystemEngines::with_keychain(find_cli(&home, "claude"), find_cli(&home, "codex"));
    let service = Service::open(&dir.join("readclue.db"), Arc::new(engines))
        .map_err(|e| format!("không mở được cơ sở dữ liệu: {:?}", e.kind))?;
    rc_app::run(Arc::new(service)).map_err(|e| format!("không mở được cửa sổ: {e}"))
}

/// `HOME` thiếu hoặc tương đối thì không đoán: dữ liệu sẽ rơi vào thư mục đang đứng.
fn home_dir(home: Option<OsString>) -> Option<PathBuf> {
    home.map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Dữ liệu học sinh: thư mục mới tạo chỉ chủ máy đọc được.
fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

/// Chỉ tìm ở vị trí đã biết, không theo `PATH`, để CLI giả đặt đầu `PATH` không được chạy (T8).
fn find_cli(home: &Path, name: &str) -> Option<PathBuf> {
    [
        home.join(".local/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]
    .into_iter()
    .map(|dir| dir.join(name))
    .find(|path| is_executable(path))
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    let runnable = std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let runnable = true;
    meta.is_file() && runnable
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn main_rejects_a_missing_or_relative_home() {
        assert_eq!(home_dir(None), None);
        assert_eq!(home_dir(Some("".into())), None);
        assert_eq!(home_dir(Some("tuong/doi".into())), None);
        assert_eq!(home_dir(Some("/Users/a".into())), Some("/Users/a".into()));
    }

    #[test]
    fn main_finds_only_executable_files_in_known_places() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        // Tên không có thật, để không đụng CLI đang cài trên máy.
        let name = "rc-main-test-cli";
        assert_eq!(find_cli(home.path(), name), None);

        let path = bin.join(name);
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(find_cli(home.path(), name), None);

        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find_cli(home.path(), name), Some(path));
    }

    #[test]
    fn main_creates_the_data_directory_for_the_owner_only() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("a/ReadClue");
        create_private_dir(&dir).unwrap();
        create_private_dir(&dir).unwrap();
        let mode = fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
