//! The editor's cloud rows, stubbed inert: no cloud, so nothing to show.
#![allow(dead_code)]

use gpui::{AnyElement, Context, Window};

/// The "syncing…" row over a cloud-backed page: never shown.
pub fn sync_bar_el(
    _w: &mut crate::app::Workspace,
    _window: &mut Window,
    _cx: &mut Context<crate::app::Workspace>,
) -> Option<AnyElement> {
    None
}
