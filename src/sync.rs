//! Sync: one top folder against a GitHub repository, without git — the engine in
//! `fdl_core::remote` pulls, merges here and pushes one commit ([`sync_design`], docs/design/sync.md).
//!
//! What a folder remembers of its sync — the remote, the branch, the last commit reached, the
//! blob id of every file — is this computer's, kept in `<folder>/.quiet/sync/` (`.quiet` is
//! never uploaded but its shared parts). The sign-in is not: a token belongs to this app, not to
//! the folder, so it stays in the app's settings and never travels with the notes.
//!
//! Everything here runs off the interface thread: one thread per sync, the result handed back
//! to [`Workspace::sync_now`]'s caller through the app.
// On targets with no HTTP transport the bodies below are inert stubs, so their
// parameters and imports legitimately go unused there.
#![cfg_attr(
    any(target_family = "wasm", target_os = "ios"),
    allow(unused_imports, unused_variables, dead_code, clippy::needless_return)
)]
use crate::app::Workspace;
use crate::localized_format;
#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
use fdl_core::remote::UreqHttp;
use fdl_core::remote::device::Step;
use fdl_core::remote::engine::{self, Dir, Options, Outcome};
use fdl_core::remote::{Error, GitHub, SyncRemote};

/// On targets with no HTTP transport (wasm, iOS), signing in and syncing cannot happen.
#[cfg(any(target_family = "wasm", target_os = "ios"))]
fn no_transport() -> String {
    "Signing in and syncing are not available on this platform yet".into()
}
use gpui::{Context, Window};
use std::path::{Path, PathBuf};

/// Where a folder keeps what its remote looked like last time (never uploaded).
pub fn state_dir(root: &Path) -> PathBuf {
    root.join(fdl_core::store::internal_name_at(root))
        .join("sync")
}

/// What a sync needs to know: the repository, the branch, the sign-in, and the proxy if one is set.
#[derive(Clone, Debug, Default)]
pub struct Config {
    /// `owner/name`.
    pub repo: String,
    pub branch: String,
    pub token: String,
    pub proxy: String,
}

/// Where the sign-in lives: the app's own folder, deliberately **not** the library — the library
/// is a folder people share (Syncthing, a network drive) and a token must not travel with notes.
/// Windows `%APPDATA%\Atonacht\sync-token`, macOS `~/Library/Application Support/Atonacht/`,
/// elsewhere `$XDG_CONFIG_HOME/atonacht/sync-token`.
pub fn token_file() -> PathBuf {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    };
    base.join(if cfg!(target_os = "windows") {
        "Atonacht"
    } else {
        "atonacht"
    })
    .join("sync-token")
}

/// The token this computer keeps, or empty. Read only by the sync page and [`run`].
pub fn stored_token() -> String {
    std::fs::read_to_string(token_file())
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

/// Remember a token, or forget it when handed an empty one.
pub fn store_token(token: &str) {
    let path = token_file();
    let token = token.trim();
    if token.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, token);
}

/// Where the sign-in's refresh token lives: beside the token, same rules. A GitHub App's
/// user token expires in hours; the refresh token is what quietly gets a new one, so the
/// person signs in once and never thinks about it again.
pub fn refresh_file() -> PathBuf {
    token_file().with_file_name("sync-refresh")
}

/// The refresh token this computer keeps, or empty.
pub fn stored_refresh() -> String {
    std::fs::read_to_string(refresh_file())
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

/// Remember a refresh token, or forget it when handed an empty one.
pub fn store_refresh(token: &str) {
    let path = refresh_file();
    let token = token.trim();
    if token.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, token);
}

/// Turn what a person pastes into `owner/name`: a repository URL, an `ssh` address, a bare
/// name (filled with the signed-in login when known), or the address itself. Anything else
/// comes back as written and the page says what shape it wants.
pub fn normalize_repo(input: &str, login: &str) -> String {
    let mut s = input.trim().to_string();
    if let Some(i) = s.find("github.com") {
        s = s[i + "github.com".len()..]
            .trim_start_matches(['/', ':'])
            .to_string();
    }
    s = s.trim_end_matches('/').to_string();
    if let Some(i) = s.rfind(".git") {
        s.truncate(i);
    }
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty()).collect();
    match parts.len() {
        2 => format!("{}/{}", parts[0], parts[1]),
        1 if !login.is_empty() => format!("{login}/{}", parts[0]),
        _ => s,
    }
}

/// Whether `s` reads as a repository address (`owner/name`).
pub fn looks_like_repo(s: &str) -> bool {
    let mut it = s.split('/');
    matches!((it.next(), it.next(), it.next()), (Some(o), Some(n), None) if !o.is_empty() && !n.is_empty() && !o.contains(char::is_whitespace) && !n.contains(char::is_whitespace))
}

/// Whether the device sign-in can run at all (its client id is registered).
pub fn signin_available() -> bool {
    fdl_core::remote::device::available()
}

/// Whose token this is: the login GitHub answers with, or None when it cannot be asked (offline,
/// or the token is gone). One request, only after a sync that worked.
pub fn account(cfg: &Config) -> Option<String> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return None;
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        let http = UreqHttp::new(if cfg.proxy.is_empty() {
            None
        } else {
            Some(&cfg.proxy)
        });
        let gh = GitHub::github_com(http, &cfg.repo, &cfg.token);
        gh.who().ok().filter(|s| !s.is_empty())
    }
}

/// The repositories this sign-in can reach, newest first — the sign-in page's picker list.
pub fn repositories(cfg: &Config) -> std::result::Result<Vec<String>, Error> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return Err(Error::Offline(no_transport()));
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        let http = UreqHttp::new(if cfg.proxy.is_empty() {
            None
        } else {
            Some(&cfg.proxy)
        });
        let gh = GitHub::github_com(http, &cfg.repo, &cfg.token);
        gh.my_repositories()
    }
}

/// Fetch the picker list once for a workspace that already has a token (called from
/// the page's render when nothing has been fetched yet). Render takes `&self`, so the
/// once-only flag lives in a `Cell` on the workspace; this just runs the fetch.
pub fn load_repos_once(_w: &Workspace, cx: &mut Context<Workspace>) {
    let cfg = Config::from_settings();
    if cfg.token.is_empty() {
        return;
    }
    let weak = cx.entity().downgrade();
    cx.spawn(async move |_, cx| {
        let got = cx
            .background_executor()
            .spawn(async move { repositories(&cfg) })
            .await;
        if let Ok(list) = got {
            let _ = weak.update(cx, |w, cx| {
                w.sync_repos = list;
                cx.notify();
            });
        }
    })
    .detach();
}

/// Make a private repository named `name` for this sign-in; its `owner/name` comes back.
pub fn create_repository(cfg: &Config, name: &str) -> std::result::Result<String, Error> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return Err(Error::Offline(no_transport()));
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        let http = UreqHttp::new(if cfg.proxy.is_empty() {
            None
        } else {
            Some(&cfg.proxy)
        });
        let gh = GitHub::github_com(http, &cfg.repo, &cfg.token);
        gh.create_repository(name)
    }
}

/// One step of signing in from the app: ask for a code, or poll whether it was approved.
pub enum SigninStep {
    /// A code was issued: show it, open the page, then poll with `device_code`.
    Code {
        code: String,
        url: String,
        device_code: String,
        interval: u64,
    },
    /// The browser is open on the code; poll again after this many seconds.
    Waiting { interval: u64 },
    /// The approval landed: the token (and refresh token) to keep.
    Done { token: String, refresh: String },
    /// Nothing came of it: a key for the page's plain words.
    Gone(String),
}

#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
fn signin_http() -> UreqHttp {
    let p = crate::settings::prefs();
    UreqHttp::new(if p.sync_proxy.trim().is_empty() {
        None
    } else {
        Some(p.sync_proxy.trim())
    })
}

/// Step one of the sign-in: get a code to show, and the page to open it on. The caller
/// keeps the `device_code` and polls with it through [`signin_poll`].
pub fn signin_begin() -> std::result::Result<SigninStep, Error> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return Err(Error::Offline(no_transport()));
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        use fdl_core::remote::device::{self, Step};
        Ok(match device::begin(&signin_http())? {
            Step::Code {
                code,
                url,
                device_code,
                interval,
            } => SigninStep::Code {
                code,
                url,
                device_code,
                interval,
            },
            Step::Gone(k) => SigninStep::Gone(k),
            _ => SigninStep::Gone("bad-step".into()),
        })
    }
}

/// Poll once: still waiting, approved, or gone.
pub fn signin_poll(device_code: &str) -> std::result::Result<SigninStep, Error> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return Err(Error::Offline(no_transport()));
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        Ok(
            match fdl_core::remote::device::poll(&signin_http(), device_code)? {
                Step::Wait(s) => SigninStep::Waiting { interval: s },
                Step::Done { token, refresh } => SigninStep::Done { token, refresh },
                Step::Gone(k) => SigninStep::Gone(k),
                Step::Code { .. } => SigninStep::Gone("bad-step".into()),
            },
        )
    }
}

impl Config {
    /// Filled from the settings, with the branch's default when nothing was chosen. The token
    /// comes off disk rather than out of the library's preferences (see [`token_file`]).
    pub fn from_settings() -> Self {
        let p = crate::settings::prefs();
        Config {
            repo: p.sync_repo.trim().to_string(),
            branch: if p.sync_branch.trim().is_empty() {
                "main".into()
            } else {
                p.sync_branch.trim().to_string()
            },
            token: stored_token(),
            proxy: p.sync_proxy.trim().to_string(),
        }
    }

    /// Why this cannot run yet, in words for the page; None when it can.
    pub fn missing(&self) -> Option<&'static str> {
        if self.repo.is_empty() {
            return Some(crate::settings::tr(
                "先填仓库，作者/名字 这样写",
                "A repository is needed, owner/name",
            ));
        }
        if !looks_like_repo(&self.repo) {
            return Some(crate::settings::tr(
                "仓库要写成 作者/名字，粘贴网址也行",
                "The repository reads owner/name — pasting its web address works too",
            ));
        }
        if self.token.is_empty() {
            return Some(crate::settings::tr(
                "先登录 GitHub，或填一个有这个仓库 Contents 读写权的令牌",
                "Sign in with GitHub first, or use a token with Contents read and write for this repository",
            ));
        }
        None
    }
}

/// One sync of `root` with the remote in `cfg`, over the system curl (the same path the app's
/// downloads take, so the proxy settings apply). `done` gets the outcome; `on_file` progress.
/// A rejected sign-in (token expired or revoked) gets one quiet retry through the refresh
/// token when this computer has one: the person signed in once and never has to again.
pub fn run(root: &Path, cfg: &Config) -> std::result::Result<Outcome, Error> {
    let first = run_once(root, cfg);
    match (&first, stored_refresh()) {
        (Err(Error::Auth(_)), r) if !r.is_empty() && !cfg.token.is_empty() => {
            #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
            let refreshed = fdl_core::remote::device::refresh_token(&signin_http(), &r);
            #[cfg(any(target_family = "wasm", target_os = "ios"))]
            let refreshed: std::result::Result<(String, String), Error> =
                Err(Error::Offline(no_transport()));
            match refreshed {
                Ok((token, new_refresh)) if !token.is_empty() => {
                    store_token(&token);
                    if !new_refresh.is_empty() {
                        store_refresh(&new_refresh);
                    }
                    let mut cfg2 = cfg.clone();
                    cfg2.token = token;
                    run_once(root, &cfg2)
                }
                _ => first,
            }
        }
        _ => first,
    }
}

fn run_once(root: &Path, cfg: &Config) -> std::result::Result<Outcome, Error> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    {
        return Err(Error::Offline(no_transport()));
    }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        let http = UreqHttp::new(if cfg.proxy.is_empty() {
            None
        } else {
            Some(&cfg.proxy)
        });
        let remote = GitHub::github_com(http, &cfg.repo, &cfg.token);
        sync_with(root, cfg, &remote)
    }
}

/// [`run`] for any remote: the engine's own tests drive this with an in-memory one.
pub fn sync_with(
    root: &Path,
    cfg: &Config,
    remote: &dyn SyncRemote,
) -> std::result::Result<Outcome, Error> {
    let folder = Dir(root.to_path_buf());
    let dir = state_dir(root);
    // The engine reads the repository and the branch out of the state it keeps: a different
    // repository starts over (its commit and blob ids mean nothing here), a different branch
    // keeps the record of the files and moves it.
    let state = engine::State::load(&dir)?;
    if state.repo != cfg.repo {
        engine::State::new(&cfg.repo, &cfg.branch).save(&dir)?;
    } else if state.branch != cfg.branch {
        let mut state = state;
        state.branch = cfg.branch.clone();
        state.save(&dir)?;
    }
    let copy = |path: &str| conflict_copy(path);
    let message = |files: &[String]| commit_message(files);
    let o = Options::new(&copy, &message);
    engine::sync(&folder, remote, &dir, &o)
}

/// What a commit says it carried: the count, and the first few names.
pub fn commit_message(files: &[String]) -> String {
    let mut names: Vec<&str> = files
        .iter()
        .map(|p| p.rsplit('/').next().unwrap_or(p))
        .collect();
    names.truncate(5);
    if files.len() <= 5 {
        format!("Sync from Atonacht: {}", names.join(", "))
    } else {
        format!(
            "Sync from Atonacht: {} files, {}",
            files.len(),
            names.join(", ")
        )
    }
}

/// A second copy of a page both sides changed (D6: the copy stays, the person compares).
fn conflict_copy(path: &str) -> String {
    let (stem, ext) = match path.rsplit_once('.') {
        Some((s, e)) if !s.rsplit('/').next().unwrap_or("").contains('.') => {
            (s.to_string(), format!(".{e}"))
        }
        _ => (path.to_string(), String::new()),
    };
    let when = crate::time::now_ms().to_string();
    format!("{stem} (conflict {when}){ext}")
}

/// Whether the result is a failure (the dot on the page goes red rather than green).
pub fn failed(r: &std::result::Result<Outcome, Error>) -> bool {
    r.is_err()
}

/// How long ago, in words: "just now", "3 minutes ago", "2 hours ago", "3 days ago".
pub fn when_words(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => crate::settings::tr("刚刚", "just now").to_string(),
        60..=3599 if secs < 120 => localized_format!("1 分钟前", "1 minute ago"),
        60..=3599 => localized_format!("{} 分钟前", "{} minutes ago", secs / 60),
        3600..=86399 if secs < 7200 => localized_format!("1 小时前", "1 hour ago"),
        3600..=86399 => localized_format!("{} 小时前", "{} hours ago", secs / 3600),
        86400..=172799 => localized_format!("1 天前", "1 day ago"),
        _ => localized_format!("{} 天前", "{} days ago", secs / 86400),
    }
}

/// What a folder looks like from outside, cheaply: how many notes, and the newest of them with
/// its size. Enough to tell "nothing was written since the last sync" from "something was".
pub fn fingerprint(root: &Path) -> (usize, u64, u64) {
    fn walk(dir: &Path, n: &mut usize, newest: &mut u64, size: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if fdl_core::store::is_internal_name(&name)
                || name == ".trash"
                || name == ".git"
                || name == ".stfolder"
            {
                continue;
            }
            let path = e.path();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                walk(&path, n, newest, size);
                continue;
            }
            *n += 1;
            *size += md.len();
            let ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if ms > *newest {
                *newest = ms
            }
        }
    }
    let (mut n, mut newest, mut size) = (0usize, 0u64, 0u64);
    walk(root, &mut n, &mut newest, &mut size);
    (n, newest, size)
}

/// How a sync's result reads on the page: one line, and what went wrong in plain words.
pub fn report(r: &std::result::Result<Outcome, Error>) -> (String, Vec<String>) {
    match r {
        Ok(o) if o.needs_choice => (
            crate::settings::tr(
                "两边都有内容，这次什么都没做",
                "Both sides have notes; nothing was done this time",
            )
            .to_string(),
            vec![],
        ),
        Ok(o) => {
            let (up, down, merged) = (o.uploaded.len(), o.downloaded.len(), o.merged.len());
            let mut line = if up == 0 && down == 0 && merged == 0 {
                localized_format!("已经是最新的", "Already up to date").to_string()
            } else {
                localized_format!(
                    "同步好了：上送 {}，取回 {}，合并 {}",
                    "Synced: {} sent, {} taken, {} merged",
                    up,
                    down,
                    merged
                )
            };
            if o.needs_choice {
                line = localized_format!(
                    "两边都有内容，这次什么都没做",
                    "Both sides have notes; nothing was done this time"
                );
            }
            let mut rest: Vec<String> = o
                .conflicts
                .iter()
                .map(|(p, c, n)| {
                    localized_format!(
                        "{}：{} 处两边都改了，对方的一份在 {}",
                        "{}: {} places changed on both sides; their copy is {}",
                        p,
                        n,
                        c
                    )
                })
                .collect();
            rest.extend(o.too_large.iter().map(|(p, n)| {
                localized_format!(
                    "{}：{} MB，GitHub 不肯收",
                    "{}: {} MB, too large for GitHub",
                    p,
                    n / 1_000_000
                )
            }));
            rest.extend(o.skipped.iter().map(|p| {
                localized_format!(
                    "{}：这个名字这个系统写不了",
                    "{}: this system cannot write that name",
                    p
                )
            }));
            (line, rest)
        }
        Err(e) => {
            let line = match e {
                Error::Offline(_) => crate::settings::tr(
                    "连不上：检查网络或代理",
                    "Cannot reach GitHub: check the network or the proxy",
                )
                .to_string(),
                Error::Auth(_) => crate::settings::tr(
                    "登录不行了：令牌过期或没有这个仓库的权限",
                    "Not signed in: the token expired or cannot reach this repository",
                )
                .to_string(),
                Error::NotFound(_) => crate::settings::tr(
                    "找不到这个仓库，或者它不归这个令牌用",
                    "No such repository, or not this token's",
                )
                .to_string(),
                Error::RateLimited { .. } => crate::settings::tr(
                    "GitHub 让等一会儿再同步",
                    "GitHub asked to wait before the next sync",
                )
                .to_string(),
                _ => localized_format!("没同步成：{}", "The sync did not finish: {}", e),
            };
            (line, vec![])
        }
    }
}

/// A note both sides changed. Kept after the sync that found it, so the page can still say so a
/// week later: `path` is ours, `copy` is theirs when the merger could not put them together
/// (empty when it could, and `regions` places kept this device's text).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Conflict {
    pub path: String,
    pub copy: String,
    pub regions: usize,
    pub when: u64,
}

fn conflicts_file(root: &Path) -> PathBuf {
    state_dir(root).join("conflicts.json")
}

/// What this folder's last sync left to compare.
pub fn conflicts(root: &Path) -> Vec<Conflict> {
    std::fs::read(conflicts_file(root))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Write down what a sync found, or nothing when it found nothing.
pub fn save_conflicts(root: &Path, found: &[Conflict]) -> std::io::Result<()> {
    let path = conflicts_file(root);
    if found.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?
    }
    let bytes = serde_json::to_vec_pretty(found).unwrap_or_default();
    std::fs::write(path, bytes)
}

/// "Keep mine": forget the copy next to the note.
/// One side of a conflict as it reads now, cut to `lines` lines: `their` reads the copy the
/// merge left beside the note, the note itself otherwise.
pub fn side_text(root: &Path, c: &Conflict, theirs: bool, lines: usize) -> String {
    let rel = if theirs {
        c.copy.as_str()
    } else {
        c.path.as_str()
    };
    if rel.is_empty() {
        return String::new();
    }
    let Ok(text) = std::fs::read_to_string(root.join(rel)) else {
        return String::new();
    };
    let total = text.lines().count();
    let mut out = text.lines().take(lines).collect::<Vec<_>>().join("\n");
    if total > lines {
        if out.is_empty() {
            out.push('…')
        } else {
            out.push_str("\n…")
        }
    }
    out
}

pub fn keep_mine(root: &Path, c: &Conflict) -> std::io::Result<()> {
    if !c.copy.is_empty() {
        let _ = std::fs::remove_file(root.join(&c.copy));
    }
    let left: Vec<Conflict> = conflicts(root)
        .into_iter()
        .filter(|x| x.path != c.path)
        .collect();
    save_conflicts(root, &left)
}

/// "Keep theirs": the copy becomes the note.
pub fn keep_theirs(root: &Path, c: &Conflict) -> std::io::Result<()> {
    if !c.copy.is_empty() {
        std::fs::rename(root.join(&c.copy), root.join(&c.path))?;
    }
    let left: Vec<Conflict> = conflicts(root)
        .into_iter()
        .filter(|x| x.path != c.path)
        .collect();
    save_conflicts(root, &left)
}

/// Which way a note went in the last sync.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Sent,
    Taken,
    Merged,
}

impl Way {
    /// The mark the page shows before the note's name.
    pub fn mark(self) -> &'static str {
        match self {
            Way::Sent => "\u{2191}",
            Way::Taken => "\u{2193}",
            Way::Merged => "\u{21c4}",
        }
    }
}

/// A note that moved, and the way it went.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    pub path: String,
    pub way: Way,
}

/// What one folder's sync is doing, or last did: the row on the page reads this.
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub running: bool,
    /// The last line, when it last ran, and whether it failed.
    pub status: String,
    pub when: Option<std::time::SystemTime>,
    pub bad: bool,
    /// The failure was the sign-in (expired/revoked): the page offers to sign in again.
    pub auth: bool,
    pub detail: Vec<String>,
    /// The folder as it looked after the last sync, and at the last tick.
    pub mark: Option<(usize, u64, u64)>,
    pub prev: Option<(usize, u64, u64)>,
    pub pending: bool,
    /// What the last sync actually moved, note by note: paths, never the text.
    pub moved: Vec<Change>,
}

/// The branch a folder syncs to: `main` for the first one, its own name after that, so two
/// folders in one repository never write over each other.
pub fn branch_for(folder: &str, primary: &str) -> String {
    if folder == primary {
        let b = crate::settings::prefs().sync_branch.trim().to_string();
        if b.is_empty() { "main".into() } else { b }
    } else {
        let name = Path::new(folder)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let slug: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let slug = slug.trim_matches('-').to_string();
        if slug.is_empty() {
            "notes".into()
        } else {
            slug
        }
    }
}

/// The folders switched on, in the order they were added.
pub fn folders() -> Vec<String> {
    crate::settings::prefs()
        .sync_folders
        .iter()
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty())
        .collect()
}

impl Workspace {
    /// Every fifteen seconds: has a folder changed, and has it stopped changing? Then sync it, if
    /// its switch says so. Nothing runs without a repository, a token and a folder.
    pub(crate) fn start_sync_tick(cx: &mut Context<Self>) {
        cx.spawn(async move |w, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(15))
                    .await;
                if w.update(cx, |w, cx| w.sync_tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn sync_tick(&mut self, cx: &mut Context<Self>) {
        if self.sync_running_total() {
            return;
        }
        let cfg = Config::from_settings();
        if cfg.missing().is_some() {
            return;
        }
        for folder in folders() {
            if self.sync_run(&folder).running {
                continue;
            }
            let root = PathBuf::from(&folder);
            if !root.is_dir() {
                continue;
            }
            let run = self.sync_run(&folder);
            let mark = fingerprint(&root);
            // Same as after the last sync: nothing was written, nothing to send.
            if run.mark == Some(mark) {
                self.runs.entry(folder).or_default().pending = false;
                continue;
            }
            // Changed, and changed again since the last look: still being typed into. Wait.
            if !run.pending || run.prev != Some(mark) {
                let r = self.runs.entry(folder).or_default();
                r.pending = true;
                r.prev = Some(mark);
                return;
            }
            self.sync_now_at(folder, cx);
            return;
        }
    }

    pub(crate) fn sync_run(&self, folder: &str) -> Run {
        self.runs.get(folder).cloned().unwrap_or_default()
    }

    fn sync_running_total(&self) -> bool {
        self.runs.values().any(|r| r.running)
    }

    /// Settings › Sync: the folder was switched on or off. Switching one off keeps what its
    /// remote reached, so switching it back on continues rather than starting over.
    pub(crate) fn toggle_sync_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        self.set_pref(
            |p| {
                if let Some(i) = p.sync_folders.iter().position(|f| f == &folder) {
                    p.sync_folders.remove(i);
                } else {
                    p.sync_folders.push(folder.clone());
                }
            },
            cx,
        );
        self.runs.entry(folder).or_default().pending = false;
    }

    /// One folder's sync, now.
    pub(crate) fn sync_now_at(&mut self, folder: String, cx: &mut Context<Self>) {
        if self.sync_run(&folder).running {
            return;
        }
        {
            let r = self.runs.entry(folder.clone()).or_default();
            r.running = true;
            r.pending = false;
            r.status = crate::settings::tr("同步中…", "Syncing…").to_string();
        }
        cx.notify();
        let repo = crate::settings::prefs().sync_repo.trim().to_string();
        let mut cfg = Config::from_settings();
        cfg.branch = branch_for(&folder, &folders().first().cloned().unwrap_or_default());
        let root = PathBuf::from(&folder);
        let after = root.clone();
        let cfg_for_who = cfg.clone();
        let task = cx
            .background_executor()
            .spawn(async move { run(&root, &cfg) });
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let r = task.await;
            let who = if r.is_ok() {
                account(&cfg_for_who)
            } else {
                None
            };
            let (line, detail) = report(&r);
            let moved: Vec<Change> = match &r {
                Ok(o) => o
                    .uploaded
                    .iter()
                    .map(|p| Change {
                        path: p.clone(),
                        way: Way::Sent,
                    })
                    .chain(o.downloaded.iter().map(|p| Change {
                        path: p.clone(),
                        way: Way::Taken,
                    }))
                    .chain(o.merged.iter().map(|p| Change {
                        path: p.clone(),
                        way: Way::Merged,
                    }))
                    // The app's own bookkeeping under `.quiet/` is not a note anyone wants listed.
                    .filter(|c| {
                        !c.path.starts_with(".atonacht/")
                            && !c.path.starts_with(".quiet/")
                            && !c.path.contains("/.atonacht/")
                            && !c.path.contains("/.quiet/")
                    })
                    .collect(),
                Err(_) => Vec::new(),
            };
            let bad = failed(&r);
            let auth = matches!(&r, Err(Error::Auth(_)));
            if let Ok(o) = &r {
                let now = crate::time::now_ms();
                let found: Vec<Conflict> = o
                    .conflicts
                    .iter()
                    .map(|(path, copy, regions)| Conflict {
                        path: path.clone(),
                        copy: copy.clone(),
                        regions: *regions,
                        when: now,
                    })
                    .collect();
                let _ = save_conflicts(&after, &found);
            }
            let mark = fingerprint(&after);
            let _ = weak.update(cx, |w, cx| {
                {
                    let run = w.runs.entry(folder.clone()).or_default();
                    run.running = false;
                    run.status = line;
                    run.detail = detail.clone();
                    run.bad = bad;
                    run.auth = auth;
                    run.when = Some(std::time::SystemTime::now());
                    run.mark = Some(mark);
                    run.prev = Some(mark);
                    run.pending = false;
                    run.moved = moved.clone();
                }
                if who.is_some() {
                    w.sync_account = who;
                }
                if !detail.is_empty() {
                    let line = detail.join(" · ");
                    crate::notify::post(
                        crate::settings::tr("同步有情况", "Sync had something to say"),
                        &line,
                    );
                }
                cx.notify();
            });
        })
        .detach();
        let _ = repo;
    }

    /// Every switched-on folder, now (the page's Sync now). With a dead sign-in the page
    /// has already offered "Sign in again"; pressing this must not silently do nothing,
    /// so it routes to the sign-in instead.
    pub(crate) fn sync_all(&mut self, cx: &mut Context<Self>) {
        if self.runs.values().any(|r| r.auth) {
            self.sign_in(cx);
            return;
        }
        for f in folders() {
            self.sync_now_at(f, cx)
        }
    }

    /// Settings › Sync's "Sign out": forget the token on this computer, and who it belonged to.
    pub(crate) fn sign_out(&mut self, cx: &mut Context<Self>) {
        store_token("");
        store_refresh("");
        self.sync_account = None;
        self.sync_repos.clear();
        self.signin_code = None;
        self.signin_gone = None;
        self.sync_token_field.update(cx, |f, cx| f.set_text("", cx));
        for run in self.runs.values_mut() {
            run.status = crate::settings::tr("已退出", "Signed out").to_string();
            run.when = None;
            run.bad = false;
            run.mark = None;
        }
        cx.notify();
    }

    /// Settings › Sync's "Sign in with GitHub": ask for a code, open the browser on it, and
    /// poll until the person approves. The token lands where a pasted one would; the refresh
    /// token beside it keeps it alive. A picker of repositories follows on its own.
    pub(crate) fn sign_in(&mut self, cx: &mut Context<Self>) {
        if self.signin_code.is_some() || !signin_available() {
            return;
        }
        self.signin_gone = None;
        cx.notify();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let begun = cx
                .background_executor()
                .spawn(async move { signin_begin() })
                .await;
            let (code, url, device_code, mut interval) = match begun {
                Ok(SigninStep::Code {
                    code,
                    url,
                    device_code,
                    interval,
                }) => (code, url, device_code, interval),
                Ok(SigninStep::Gone(k)) => {
                    let _ = weak.update(cx, |w, cx| {
                        w.signin_gone = Some(k);
                        cx.notify();
                    });
                    return;
                }
                Ok(_) => return,
                Err(e) => {
                    let _ = weak.update(cx, |w, cx| {
                        w.signin_gone = Some(match e {
                            Error::Offline(_) => "offline".into(),
                            _ => "failed".into(),
                        });
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = weak.update(cx, |w, cx| {
                w.signin_code = Some(code);
                cx.notify();
            });
            cx.update(|app| app.open_url(&url));
            // Poll until approved, denied, expired or the page is left behind. Each poll
            // is one request; GitHub's interval paces them.
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(interval))
                    .await;
                let still = weak
                    .update(cx, |w, _| w.signin_code.is_some())
                    .unwrap_or(false);
                if !still {
                    return;
                }
                let dc = device_code.clone();
                let step = cx
                    .background_executor()
                    .spawn(async move { signin_poll(&dc) })
                    .await;
                match step {
                    Ok(SigninStep::Waiting { interval: s }) => interval = s,
                    Ok(SigninStep::Done { token, refresh }) => {
                        store_token(&token);
                        store_refresh(&refresh);
                        let _ = weak.update(cx, |w, cx| {
                            w.signin_code = None;
                            w.signin_gone = None;
                            w.load_repos(cx);
                        });
                        return;
                    }
                    Ok(SigninStep::Gone(k)) => {
                        let _ = weak.update(cx, |w, cx| {
                            w.signin_code = None;
                            // Unknown keys (and transport errors above) get the precise
                            // words; only the named ones keep their own.
                            w.signin_gone =
                                Some(if matches!(k.as_str(), "denied" | "expired" | "offline") {
                                    k
                                } else {
                                    "failed".into()
                                });
                            cx.notify();
                        });
                        return;
                    }
                    Ok(_) => return,
                    Err(e) => {
                        let _ = weak.update(cx, |w, cx| {
                            w.signin_code = None;
                            w.signin_gone = Some(match e {
                                Error::Offline(_) => "offline".into(),
                                _ => "failed".into(),
                            });
                            cx.notify();
                        });
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// Fetch the repositories this sign-in can write to, for the picker.
    pub(crate) fn load_repos(&mut self, cx: &mut Context<Self>) {
        let cfg = Config::from_settings();
        if cfg.token.is_empty() {
            return;
        }
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let got = cx
                .background_executor()
                .spawn(async move { repositories(&cfg) })
                .await;
            if let Ok(list) = got {
                let _ = weak.update(cx, |w, cx| {
                    w.sync_repos = list;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// "+ New private repository": make `atonacht-vault` for this sign-in and pick it.
    pub(crate) fn create_repo(&mut self, cx: &mut Context<Self>) {
        let cfg = Config::from_settings();
        if cfg.token.is_empty() {
            return;
        }
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let made = cx
                .background_executor()
                .spawn(async move { create_repository(&cfg, "atonacht-vault") })
                .await;
            if let Some(full) = made.ok().filter(|f| !f.is_empty()) {
                let _ = weak.update(cx, |w, cx| {
                    if !w.sync_repos.contains(&full) {
                        w.sync_repos.insert(0, full.clone());
                    }
                    w.sync_repo_field.update(cx, |f, cx| f.set_text(&full, cx));
                    w.set_pref(|p| p.sync_repo = full, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Settings › Sync's "Add folder…": a folder from the system's own panel, switched on.
    pub(crate) fn choose_sync_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(crate::settings::tr("同步这个文件夹", "Sync this folder").into()),
            extensions: None,
        });
        cx.spawn_in(window, async move |w, cx| {
            let Some(paths) = prompt.await.ok().and_then(Result::ok).flatten() else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let shown = dir.to_string_lossy().replace('\\', "/");
            let _ = w.update_in(cx, |w, _window, cx| w.toggle_sync_folder(shown, cx));
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdl_core::remote::FakeRemote;

    #[test]
    fn both_sides_of_a_conflict_read_from_their_own_file_cut_short() {
        let dir = std::env::temp_dir().join(format!("fdl-side-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("note.md"), "# ours\nsecond\nthird\n").unwrap();
        std::fs::write(dir.join("note.conflict.md"), "# theirs\n").unwrap();
        let c = Conflict {
            path: "note.md".into(),
            copy: "note.conflict.md".into(),
            regions: 2,
            when: 0,
        };
        assert_eq!(side_text(&dir, &c, false, 12), "# ours\nsecond\nthird");
        assert_eq!(side_text(&dir, &c, true, 12), "# theirs");
        // Cut to the lines asked for, and nothing invented when a file is gone.
        assert_eq!(side_text(&dir, &c, false, 1), "# ours\n…");
        assert_eq!(side_text(&dir, &c, true, 0), "…");
        std::fs::remove_file(dir.join("note.conflict.md")).unwrap();
        assert_eq!(side_text(&dir, &c, true, 12), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_note_that_moved_says_which_way() {
        assert_eq!(
            (Way::Sent.mark(), Way::Taken.mark(), Way::Merged.mark()),
            ("\u{2191}", "\u{2193}", "\u{21c4}")
        );
    }

    #[test]
    fn one_folder_one_remote_and_the_state_stays_out_of_it() {
        let dir = std::env::temp_dir().join(format!("fdl-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Note.md"), "# Note\n\nfirst\n").unwrap();
        let cfg = Config {
            repo: "owner/name".into(),
            branch: "main".into(),
            token: "t".into(),
            proxy: String::new(),
        };
        let remote = FakeRemote::new();
        let first = sync_with(&dir, &cfg, &remote).unwrap();
        assert_eq!(first.uploaded, ["Note.md"]);
        // Nothing changed: the second sync sends nothing, and the state it keeps is no file of the folder.
        let second = sync_with(&dir, &cfg, &remote).unwrap();
        assert!(second.uploaded.is_empty() && second.downloaded.is_empty());
        assert!(!engine::synced(".atonacht/sync/state.json"));
        // A change here goes up.
        std::fs::write(dir.join("Note.md"), "# Note\n\nsecond\n").unwrap();
        let third = sync_with(&dir, &cfg, &remote).unwrap();
        assert_eq!(third.uploaded, ["Note.md"]);
        assert!(third.commit.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_conflict_is_written_down_and_can_be_settled_both_ways() {
        let dir = std::env::temp_dir().join(format!("fdl-conflict-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Plan.md"), "mine\n").unwrap();
        std::fs::write(dir.join("Plan (conflict 7).md"), "theirs\n").unwrap();
        let c = Conflict {
            path: "Plan.md".into(),
            copy: "Plan (conflict 7).md".into(),
            regions: 0,
            when: 7,
        };
        save_conflicts(&dir, std::slice::from_ref(&c)).unwrap();
        assert_eq!(conflicts(&dir), vec![c.clone()]);
        keep_theirs(&dir, &c).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("Plan.md")).unwrap(),
            "theirs\n"
        );
        assert!(!dir.join("Plan (conflict 7).md").exists());
        assert!(conflicts(&dir).is_empty());
        std::fs::write(dir.join("Plan (conflict 8).md"), "theirs\n").unwrap();
        let c = Conflict {
            path: "Plan.md".into(),
            copy: "Plan (conflict 8).md".into(),
            regions: 0,
            when: 8,
        };
        save_conflicts(&dir, std::slice::from_ref(&c)).unwrap();
        keep_mine(&dir, &c).unwrap();
        assert!(!dir.join("Plan (conflict 8).md").exists());
        assert!(conflicts(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_folder_gets_its_own_branch() {
        assert_eq!(branch_for("C:/vault", "C:/vault"), "main");
        assert_eq!(branch_for("C:/Side Projects", "C:/vault"), "side-projects");
        assert_eq!(branch_for("C:/Notes", "C:/Notes"), "main");
    }

    #[test]
    fn the_folder_is_seen_to_change_and_to_stop() {
        let dir = std::env::temp_dir().join(format!("fdl-fingerprint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Notes")).unwrap();
        std::fs::write(dir.join("Notes/a.md"), "one\n").unwrap();
        let first = fingerprint(&dir);
        assert_eq!(first.0, 1);
        std::thread::sleep(std::time::Duration::from_millis(20));
        // Same files, one more byte: a different look, which is what says "typing happened".
        std::fs::write(dir.join("Notes/a.md"), "one two\n").unwrap();
        assert_ne!(fingerprint(&dir), first);
        // And what the state and the trash hold is not the folder's content.
        std::fs::create_dir_all(super::state_dir(&dir)).unwrap();
        std::fs::write(super::state_dir(&dir).join("state.json"), "{}").unwrap();
        let now = fingerprint(&dir);
        std::fs::write(super::state_dir(&dir).join("state.json"), "{\"repo\":1}").unwrap();
        assert_eq!(fingerprint(&dir), now);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_piece_says_which() {
        let mut cfg = Config::default();
        assert!(cfg.missing().is_some());
        cfg.repo = "owner/name".into();
        assert!(cfg.missing().is_some());
        cfg.token = "t".into();
        assert!(cfg.missing().is_none());
        assert_eq!(commit_message(&["a.md".into()]), "Sync from Atonacht: a.md");
        assert!(conflict_copy("Notes/Plan.md").contains("Plan (conflict "));
    }

    #[test]
    fn a_pasted_address_becomes_owner_name() {
        assert_eq!(
            normalize_repo("https://github.com/pham-noah/atonacht-vault", ""),
            "pham-noah/atonacht-vault"
        );
        assert_eq!(
            normalize_repo("git@github.com:pham-noah/notes.git", ""),
            "pham-noah/notes"
        );
        assert_eq!(normalize_repo("notes", "pham-noah"), "pham-noah/notes");
        assert_eq!(
            normalize_repo("  pham-noah/notes/  ", ""),
            "pham-noah/notes"
        );
        assert!(looks_like_repo("pham-noah/notes"));
        assert!(!looks_like_repo("notes"));
        assert!(!looks_like_repo("a b/c"));
        assert!(!looks_like_repo(""));
    }
}
