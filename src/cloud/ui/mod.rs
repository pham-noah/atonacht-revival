//! The cloud pages' shared vocabulary, stubbed inert (see `crate::cloud`).

use gpui::{AnyElement, Context, Div};

pub mod e2ee;
pub mod mobile;
pub mod page;
pub mod sidebar;
pub mod space;

#[derive(Clone, Debug)]
pub enum Act {
    Go(Option<page::Sub>),
    Toggle(String, bool),
    RemoveFromCloud(String, String),
}

/// A row wired to a cloud act: with the stub runtime nothing happens, the
/// same as upstream's handler on a signed-out account.
pub fn send(_on: bool, _act: Act) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) {
    |_, _, _| {}
}

/// "多久前": how long ago a millisecond timestamp was, in the settings' words.
pub fn ago(ms: u64) -> String {
    let d = fdl_core::time::now_ms().saturating_sub(ms);
    if d < 60_000 {
        crate::settings::tr("刚刚", "just now").into()
    } else if d < 3_600_000 {
        crate::localized_format!("{} 分钟前", "{} min ago", d / 60_000)
    } else if d < 86_400_000 {
        crate::localized_format!("{} 小时前", "{} h ago", d / 3_600_000)
    } else {
        crate::localized_format!("{} 天前", "{} d ago", d / 86_400_000)
    }
}
