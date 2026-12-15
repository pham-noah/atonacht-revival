//! Hosted cloud sync, stubbed out.
#![allow(dead_code)]
//!
//! The fork deleted the hosted-cloud runtime (m1: `92b2277f`) — GitHub sync is
//! the sync this app offers. The app files that carry upstream's Settings ›
//! Sync page, sidebar marks and folder menus still call into `crate::cloud`,
//! so this module keeps the shape they compile against, inert: never signed
//! in, no folder ever syncs, every version read fails. `Cloud` is never
//! installed as a global, so `try_global`/`has_global` callers see "no cloud"
//! and their local paths run.

use fdl_core::remote::cloud::api::FileVersion;
use fdl_core::remote::cloud::status::{CloudStatus, FolderSync};
use gpui::{App, Context, Task};

pub mod editor;
pub mod ui;
pub mod web;

pub fn web_client() -> bool {
    cfg!(target_family = "wasm")
}

pub fn sync_first() -> bool {
    false
}

pub fn init(_cx: &mut App) {}

pub fn locked() -> bool {
    false
}

pub fn failed() -> Option<&'static str> {
    None
}

pub fn scan_pair() -> Option<String> {
    None
}

pub fn selfhost_entries() -> Vec<String> {
    Vec::new()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum E2eeAct {
    JoinQr(String),
    Allow(String),
    Remove,
    Dismiss,
}

/// The cloud runtime's face to the interface: signed out, nothing syncing.
/// What a mirror push reports back: nothing pushed, so nothing to report.
pub struct PushReport {
    pub too_big: Vec<String>,
}

pub struct Cloud {
    status: CloudStatus,
    view: ui::page::View,
}

impl gpui::Global for Cloud {}

impl Cloud {
    pub fn status(_cx: &App) -> CloudStatus {
        CloudStatus::default()
    }

    /// This folder's sync row, when it syncs: never on this fork.
    pub fn folder(_key: &str, _cx: &App) -> Option<FolderSync> {
        None
    }

    pub fn view(_cx: &App) -> ui::page::View {
        ui::page::View::default()
    }

    pub fn set_view(_cx: &mut App, _f: impl FnOnce(&mut ui::page::View)) {}

    pub fn history(
        _key: &str,
        _rel: &str,
        _cx: &mut App,
    ) -> Task<Result<Vec<FileVersion>, String>> {
        gpui::Task::ready(Err("cloud sync is not part of this build".into()))
    }

    pub fn folder_history(
        _key: &str,
        _root: std::path::PathBuf,
        _cx: &mut App,
    ) -> Task<Result<fdl_core::history_ops::Hist, String>> {
        gpui::Task::ready(Err("cloud sync is not part of this build".into()))
    }

    pub fn version(_key: &str, _sha: &str, _cx: &mut App) -> Task<Result<Vec<u8>, String>> {
        gpui::Task::ready(Err("cloud sync is not part of this build".into()))
    }

    pub fn sync_bar_el<T>(_cx: &mut Context<T>) -> Option<gpui::AnyElement> {
        None
    }

    pub fn conflict_bar_el<T>(_cx: &mut Context<T>) -> Option<gpui::AnyElement> {
        None
    }

    /// Where mirrors live: nowhere — mirrors ride on the cloud (`mirror_settings`).
    pub fn mirror_place(_cx: &mut App) -> Option<fdl_core::mirror::Place> {
        None
    }

    pub fn synced_commit(_key: &str, _cx: &mut App) -> Option<String> {
        None
    }

    pub fn mirror_push(
        _key: &str,
        _root: std::path::PathBuf,
        _force: bool,
        _cx: &mut App,
    ) -> Task<anyhow::Result<PushReport>> {
        Task::ready(Err(anyhow::anyhow!("mirrors are not part of this build")))
    }

    pub fn sign_in<T>(_cx: &mut Context<T>) {}
    pub fn sign_out<T>(_cx: &mut Context<T>) {}
    pub fn delete_account<T>(_cx: &mut Context<T>) {}
    pub fn rotate_key<T>(_cx: &mut Context<T>) {}
    pub fn forget_browser<T>(_cx: &mut Context<T>) {}
    pub fn set_folder<T>(_key: &str, _on: bool, _cx: &mut Context<T>) {}
    pub fn sync_now<T>(_key: Option<&str>, _cx: &mut Context<T>) {}
    pub fn offer<T>(_link: &str, _cx: &mut Context<T>) {}
    pub fn e2ee<T>(_act: E2eeAct, _cx: &mut Context<T>) {}
    pub fn export_unsynced<T>(_cx: &mut Context<T>) {}
    pub fn export_recovery<T>(_cx: &mut Context<T>) {}
    pub fn clear_history<T>(_cx: &mut Context<T>) {}
    pub fn clear_space<T>(_cx: &mut Context<T>) {}
    pub fn deploy<T>(_t: &str, _d: Option<String>, _cx: &mut Context<T>) {}
    pub fn recover<T>(_t: Option<&str>, _base: &str, _cx: &mut Context<T>) {}
    pub fn connect<T>(_cx: &mut Context<T>) {}
    pub fn separate<T>(_cx: &mut Context<T>) {}
    pub fn remove_library<T>(_cx: &mut Context<T>) {}
    pub fn purge_library<T>(_cx: &mut Context<T>) {}
    pub fn lend_fake<T>(
        _folders: &[(String, String, std::path::PathBuf, Option<String>)],
        _cx: &mut Context<T>,
    ) {
    }

    pub fn is_fake<T>(_cx: &Context<T>) -> bool {
        false
    }

    pub fn any_conflict<T>(_cx: &Context<T>) -> bool {
        false
    }

    pub fn has_conflict<T>(_path: &std::path::Path, _cx: &Context<T>) -> bool {
        false
    }

    pub fn conflict_under<T>(_dir: &std::path::Path, _cx: &Context<T>) -> bool {
        false
    }
}
