//! Where Atonacht keeps its own files on this computer: settings, the folder list, logs, caches,
//! cloud sync's state. The system's app-data and cache folders, unless the program is portable
//! (#565): a `portable.txt` beside it (Windows' ZIP, a Scoop install) keeps all of that in a
//! `data` folder beside it instead, and nothing in %APPDATA% / %LOCALAPPDATA%.

use crate::vfs::PathExt;
use std::path::PathBuf;

/// The marker beside the program that makes it portable.
pub const MARKER: &str = "portable.txt";

/// This app's folder name under the OS app-data/cache roots.
pub const APP_DIR: &str = "atonacht";
/// The folder name builds before the Atonacht rename used; read once for migration.
pub const LEGACY_APP_DIR: &str = "atonacht-md";

/// `base/APP_DIR` if it exists or `base/LEGACY_APP_DIR` does not; else the legacy folder
/// (so an existing install's data is found before the rename moves it).
pub fn app_folder(base: &std::path::Path) -> PathBuf {
    let modern = base.join(APP_DIR);
    if modern.fs_is_dir() {
        modern
    } else if base.join(LEGACY_APP_DIR).fs_is_dir() {
        base.join(LEGACY_APP_DIR)
    } else {
        modern
    }
}

/// Prefer the modern app folder under `base`, migrating the legacy one wholesale
/// when only the legacy exists. Returns the modern path either way.
pub fn migrate_app_folder(base: &std::path::Path) -> PathBuf {
    let modern = base.join(APP_DIR);
    let legacy = base.join(LEGACY_APP_DIR);
    if legacy.fs_is_dir() && !modern.fs_exists() {
        let _ = std::fs::rename(&legacy, &modern);
    }
    modern
}

/// `<program folder>/data` when the program is portable.
pub fn portable() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if cfg!(test) {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        dir.join(MARKER).is_file().then(|| dir.join("data"))
    })
    .clone()
}

/// `ATONACHT_<suffix>` if set, else the legacy `ATONACHT_MD_<suffix>` / `ATONACHT_<suffix>`
/// (the Atonacht rename's compat fallback for scripts and CI).
pub fn env_var(suffix: &str) -> Option<String> {
    std::env::var(format!("ATONACHT_{suffix}"))
        .ok()
        .or_else(|| std::env::var(format!("ATONACHT_MD_{suffix}")).ok())
        .or_else(|| std::env::var(format!("ATONACHT_{suffix}")).ok())
}

/// `env_var` as an OsString path value.
pub fn env_var_os(suffix: &str) -> Option<std::ffi::OsString> {
    env_var(suffix).map(std::ffi::OsString::from)
}

/// Whether `ATONACHT_<suffix>` (or a legacy spelling) is set at all.
pub fn env_present(suffix: &str) -> bool {
    std::env::var_os(format!("ATONACHT_{suffix}")).is_some()
        || std::env::var_os(format!("ATONACHT_MD_{suffix}")).is_some()
        || std::env::var_os(format!("ATONACHT_{suffix}")).is_some()
}

/// The system's local app data (`dirs::data_local_dir`), or the portable `data`.
pub fn data_local() -> Option<PathBuf> {
    portable().or_else(dirs::data_local_dir)
}

/// The system's cache folder (`dirs::cache_dir`), or the portable `data/cache`.
pub fn cache() -> Option<PathBuf> {
    portable().map(|d| d.join("cache")).or_else(dirs::cache_dir)
}
