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
use crate::app::Workspace;
use fdl_core::remote::engine::{self, Dir, Options, Outcome};
use fdl_core::remote::{Error, GitHub, SyncRemote, UreqHttp};
use crate::localized_format;
use gpui::{Context, Window};
use std::path::{Path, PathBuf};

/// Where a folder keeps what its remote looked like last time (never uploaded).
pub fn state_dir(root: &Path) -> PathBuf {
    root.join(".quiet").join("sync")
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
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    };
    base.join(if cfg!(target_os = "windows") { "Atonacht" } else { "atonacht" }).join("sync-token")
}

/// The token this computer keeps, or empty. Read only by the sync page and [`run`].
pub fn stored_token() -> String {
    std::fs::read_to_string(token_file()).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// Remember a token, or forget it when handed an empty one.
pub fn store_token(token: &str) {
    let path = token_file();
    let token = token.trim();
    if token.is_empty() {
        let _ = std::fs::remove_file(&path);
        return
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, token);
}

impl Config {
    /// Filled from the settings, with the branch's default when nothing was chosen. The token
    /// comes off disk rather than out of the library's preferences (see [`token_file`]).
    pub fn from_settings() -> Self {
        let p = crate::settings::prefs();
        Config { repo: p.sync_repo.trim().to_string(), branch: if p.sync_branch.trim().is_empty() { "main".into() } else { p.sync_branch.trim().to_string() }, token: stored_token(), proxy: p.sync_proxy.trim().to_string() }
    }

    /// Why this cannot run yet, in words for the page; None when it can.
    pub fn missing(&self) -> Option<&'static str> {
        if self.repo.is_empty() {
            return Some(crate::settings::tr("先填仓库，作者/名字 这样写", "A repository is needed, owner/name"))
        }
        if !self.repo.contains('/') {
            return Some(crate::settings::tr("仓库要写成 作者/名字", "The repository reads owner/name"))
        }
        if self.token.is_empty() {
            return Some(crate::settings::tr("先填令牌，在 GitHub 的 Settings › Developer settings 里建一个，只要有这个仓库的读写权", "A token is needed: GitHub Settings › Developer settings, with read and write for this repository"))
        }
        None
    }
}

/// One sync of `root` with the remote in `cfg`, over the system curl (the same path the app's
/// downloads take, so the proxy settings apply). `done` gets the outcome; `on_file` progress.
pub fn run(root: &Path, cfg: &Config) -> std::result::Result<Outcome, Error> {
    let http = UreqHttp::new(if cfg.proxy.is_empty() { None } else { Some(&cfg.proxy) });
    let remote = GitHub::github_com(http, &cfg.repo, &cfg.token);
    sync_with(root, cfg, &remote)
}

/// [`run`] for any remote: the engine's own tests drive this with an in-memory one.
pub fn sync_with(root: &Path, cfg: &Config, remote: &dyn SyncRemote) -> std::result::Result<Outcome, Error> {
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
    let mut names: Vec<&str> = files.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
    names.truncate(5);
    if files.len() <= 5 { format!("Sync from Atonacht: {}", names.join(", ")) } else { format!("Sync from Atonacht: {} files, {}", files.len(), names.join(", ")) }
}

/// A second copy of a page both sides changed (D6: the copy stays, the person compares).
fn conflict_copy(path: &str) -> String {
    let (stem, ext) = match path.rsplit_once('.') {
        Some((s, e)) if !s.rsplit('/').next().unwrap_or("").contains('.') => (s.to_string(), format!(".{e}")),
        _ => (path.to_string(), String::new()),
    };
    let when = crate::time::now_ms().to_string();
    format!("{stem} (conflict {when}){ext}")
}

/// Whether the result is a failure (the dot on the page goes red rather than green).
pub fn failed(r: &std::result::Result<Outcome, Error>) -> bool { r.is_err() }

/// How long ago, in words: "just now", "3 minutes ago", "2 hours ago", "3 days ago".
pub fn when_words(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => crate::settings::tr("刚刚", "just now").to_string(),
        60..=3599 => localized_format!("{} 分钟前", "{} minutes ago", secs / 60),
        3600..=86399 => localized_format!("{} 小时前", "{} hours ago", secs / 3600),
        _ => localized_format!("{} 天前", "{} days ago", secs / 86400),
    }
}

/// What a folder looks like from outside, cheaply: how many notes, and the newest of them with
/// its size. Enough to tell "nothing was written since the last sync" from "something was".
pub fn fingerprint(root: &Path) -> (usize, u64, u64) {
    fn walk(dir: &Path, n: &mut usize, newest: &mut u64, size: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name == ".quiet" || name == ".trash" || name == ".git" || name == ".stfolder" { continue }
            let path = e.path();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() { walk(&path, n, newest, size); continue }
            *n += 1;
            *size += md.len();
            let ms = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
            if ms > *newest { *newest = ms }
        }
    }
    let (mut n, mut newest, mut size) = (0usize, 0u64, 0u64);
    walk(root, &mut n, &mut newest, &mut size);
    (n, newest, size)
}

/// How a sync's result reads on the page: one line, and what went wrong in plain words.
pub fn report(r: &std::result::Result<Outcome, Error>) -> (String, Vec<String>) {
    match r {
        Ok(o) if o.needs_choice => (crate::settings::tr("两边都有内容，这次什么都没做", "Both sides have notes; nothing was done this time").to_string(), vec![]),
        Ok(o) => {
            let (up, down, merged) = (o.uploaded.len(), o.downloaded.len(), o.merged.len());
            let mut line = if up == 0 && down == 0 && merged == 0 {
                localized_format!("已经是最新的", "Already up to date").to_string()
            } else {
                localized_format!("同步好了：上送 {}，取回 {}，合并 {}", "Synced: {} sent, {} taken, {} merged", up, down, merged)
            };
            if o.needs_choice {
                line = localized_format!("两边都有内容，这次什么都没做", "Both sides have notes; nothing was done this time");
            }
            let mut rest: Vec<String> = o.conflicts.iter().map(|(p, c, n)| {
                localized_format!("{}：{} 处两边都改了，对方的一份在 {}", "{}: {} places changed on both sides; their copy is {}", p, n, c)
            }).collect();
            rest.extend(o.too_large.iter().map(|(p, n)| localized_format!("{}：{} MB，GitHub 不肯收", "{}: {} MB, too large for GitHub", p, n / 1_000_000)));
            rest.extend(o.skipped.iter().map(|p| localized_format!("{}：这个名字这个系统写不了", "{}: this system cannot write that name", p)));
            (line, rest)
        }
        Err(e) => {
            let line = match e {
                Error::Offline(_) => crate::settings::tr("连不上：检查网络或代理", "Cannot reach GitHub: check the network or the proxy").to_string(),
                Error::Auth(_) => crate::settings::tr("登录不行了：令牌过期或没有这个仓库的权限", "Not signed in: the token expired or cannot reach this repository").to_string(),
                Error::NotFound(_) => crate::settings::tr("找不到这个仓库，或者它不归这个令牌用", "No such repository, or not this token's").to_string(),
                Error::RateLimited { .. } => crate::settings::tr("GitHub 让等一会儿再同步", "GitHub asked to wait before the next sync").to_string(),
                _ => localized_format!("没同步成：{}", "The sync did not finish: {}", e),
            };
            (line, vec![])
        }
    }
}

impl Workspace {
    /// Settings › Sync's "Sync now": the folder picked there, on a thread of its own, the result
    /// written into the page when it comes back.
    pub(crate) fn sync_now(&mut self, cx: &mut Context<Self>) {
        if self.sync_running { return }
        self.sync_pending = false;
        let cfg = Config::from_settings();
        if let Some(why) = cfg.missing() {
            self.sync_status = why.to_string();
            self.sync_detail = vec![];
            cx.notify();
            return
        }
        let root = PathBuf::from(crate::settings::prefs().sync_folder.trim().to_string());
        if !root.is_dir() {
            self.sync_status = crate::settings::tr("文件夹不对：它不在这个系统的这个位置", "That folder is not here on this system").to_string();
            cx.notify();
            return
        }
        self.sync_running = true;
        self.sync_status = crate::settings::tr("同步中…", "Syncing…").to_string();
        self.sync_detail = vec![];
        cx.notify();
        let after = root.clone();
        let task = cx.background_executor().spawn(async move { run(&root, &cfg) });
        let root = after;
        cx.spawn(async move |w, cx| {
            let r = task.await;
            let (line, detail) = report(&r);
            let bad = failed(&r);
            let after = fingerprint(&root);
            w.update(cx, |w, cx| {
                w.sync_running = false;
                w.sync_status = line;
                w.sync_detail = detail;
                w.sync_bad = bad;
                w.sync_when = Some(std::time::SystemTime::now());
                w.sync_mark = Some(after);
                w.sync_prev = Some(after);
                w.sync_pending = false;
                // A conflict copy is a note that appeared without being typed: say so once.
                if !w.sync_detail.is_empty() {
                    let line = w.sync_detail.join(" · ");
                    crate::toast::post(crate::settings::tr("同步有情况", "Sync had something to say"), &line);
                }
                // The folder's files may have changed under the store: rescan.
                crate::disk_watch::look_again();
                cx.notify();
            }).ok();
        }).detach();
    }
}

impl Workspace {
    /// Every fifteen seconds: has the folder changed, and has it stopped changing? Then sync, if
    /// the page says so. Nothing here runs without a repository, a token and a folder.
    pub(crate) fn start_sync_tick(cx: &mut Context<Self>) {
        cx.spawn(async move |w, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_secs(15)).await;
            if w.update(cx, |w, cx| w.sync_tick(cx)).is_err() { break }
        })
        .detach();
    }

    fn sync_tick(&mut self, cx: &mut Context<Self>) {
        if self.sync_running || !crate::settings::prefs().sync_auto { return }
        let cfg = Config::from_settings();
        if cfg.missing().is_some() { return }
        let root = PathBuf::from(crate::settings::prefs().sync_folder.trim().to_string());
        if !root.is_dir() { return }
        let mark = fingerprint(&root);
        // Same as last time: nothing was written, so there is nothing to send.
        if self.sync_mark == Some(mark) { self.sync_pending = false; return }
        // Changed, and changed again since the last look: still being typed into. Wait.
        if !self.sync_pending || self.sync_prev != Some(mark) {
            self.sync_pending = true;
            self.sync_prev = Some(mark);
            return
        }
        self.sync_now(cx);
    }

    /// Settings › Sync's "Choose…": one folder, from the system's own panel.
    pub(crate) fn choose_sync_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(crate::settings::tr("同步这个文件夹", "Sync this folder").into()), extensions: None });
        cx.spawn_in(window, async move |w, cx| {
            let Some(paths) = prompt.await.ok().and_then(Result::ok).flatten() else { return };
            let Some(dir) = paths.into_iter().next() else { return };
            let shown = dir.to_string_lossy().replace('\\', "/");
            let _ = w.update_in(cx, |w, _window, cx| {
                w.set_pref(|p| p.sync_folder = shown, cx);
                w.sync_mark = None;
                w.sync_pending = false;
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdl_core::remote::FakeRemote;

    #[test]
    fn one_folder_one_remote_and_the_state_stays_out_of_it() {
        let dir = std::env::temp_dir().join(format!("fdl-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Note.md"), "# Note\n\nfirst\n").unwrap();
        let cfg = Config { repo: "owner/name".into(), branch: "main".into(), token: "t".into(), proxy: String::new() };
        let remote = FakeRemote::new();
        let first = sync_with(&dir, &cfg, &remote).unwrap();
        assert_eq!(first.uploaded, ["Note.md"]);
        // Nothing changed: the second sync sends nothing, and the state it keeps is no file of the folder.
        let second = sync_with(&dir, &cfg, &remote).unwrap();
        assert!(second.uploaded.is_empty() && second.downloaded.is_empty());
        assert!(!engine::synced(".quiet/sync/state.json"));
        // A change here goes up.
        std::fs::write(dir.join("Note.md"), "# Note\n\nsecond\n").unwrap();
        let third = sync_with(&dir, &cfg, &remote).unwrap();
        assert_eq!(third.uploaded, ["Note.md"]);
        assert!(third.commit.is_some());
        let _ = std::fs::remove_dir_all(&dir);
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
        std::fs::create_dir_all(dir.join(".quiet/sync")).unwrap();
        std::fs::write(dir.join(".quiet/sync/state.json"), "{}").unwrap();
        let now = fingerprint(&dir);
        std::fs::write(dir.join(".quiet/sync/state.json"), "{\"repo\":1}").unwrap();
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
}
