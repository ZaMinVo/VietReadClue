//! Tìm `claude` và `codex` đã cài. App mở từ Finder chỉ có `PATH` tối thiểu,
//! nên phải xem cả những thư mục cài đặt quen thuộc.

use std::{
    env,
    ffi::OsStr,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use super::CliKind;

/// Đường dẫn tuyệt đối tới CLI, `None` nếu không thấy. Không chạy gì cả.
pub fn find(kind: CliKind) -> Option<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    find_in(
        kind,
        home.as_deref(),
        env::var_os("PATH").as_deref(),
        &[Path::new("/opt/homebrew/bin"), Path::new("/usr/local/bin")],
    )
}

/// Thứ tự: thư mục của người dùng, thư mục hệ thống, rồi `PATH`.
/// Đường tương đối bị bỏ qua để thư mục đang đứng không chen được CLI giả.
pub fn find_in(
    kind: CliKind,
    home: Option<&Path>,
    path: Option<&OsStr>,
    system: &[&Path],
) -> Option<PathBuf> {
    let name = match kind {
        CliKind::Claude => "claude",
        CliKind::Codex => "codex",
    };
    let own = home.into_iter().flat_map(|home| {
        [".local/bin", ".claude/local", ".npm-global/bin"].map(|folder| home.join(folder))
    });
    let listed = path.into_iter().flat_map(env::split_paths);
    own.chain(system.iter().map(|folder| folder.to_path_buf()))
        .chain(listed)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|file| {
            fs::metadata(file)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}
