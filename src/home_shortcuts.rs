//! The phone's Home Screen long press on Atonacht's icon (iOS Quick Actions, Android App
//! Shortcuts): 新建文档, which opens a new document where 新建 would put it, its title
//! taking the keyboard. The items are set from here at launch and whenever the language
//! changes, so their words follow the app's own language (`tr`), not the system's.
//!
//! A picked item reaches the app as its type through `on_open_urls` (`Incoming`): iOS's
//! scene delegate hands the item's type over (vendor patch 0066), Android's shortcut is an
//! ACTION_VIEW intent for AtonachtActivity whose data is the type. `atonacht-shortcut:` is no
//! scheme the system knows, so no link from a page or another app can open one.

/// What the types start with.
pub const PREFIX: &str = "atonacht-shortcut:";
/// 新建文档.
pub const NEW: &str = "new";

pub fn is_shortcut(s: &str) -> bool {
    s.starts_with(PREFIX)
}

/// (type, title) of each item, in the menu's order.
fn items() -> Vec<(String, &'static str)> {
    vec![(
        format!("{PREFIX}{NEW}"),
        crate::settings::tr("新建文档", "New document"),
    )]
}

/// Sets the items, in the current language (once per language; again on the next call
/// when the app was not up yet to take them, as when the settings are first read).
pub fn install() {
    if !cfg!(target_os = "android") {
        return;
    }
    use std::sync::atomic::{AtomicU8, Ordering};
    static DONE: AtomicU8 = AtomicU8::new(u8::MAX);
    let lang = crate::settings::lang() as u8;
    if DONE.load(Ordering::Relaxed) == lang {
        return;
    }
    if set(&items()) {
        DONE.store(lang, Ordering::Relaxed);
    }
}

#[cfg(target_os = "android")]
fn set(items: &[(String, &'static str)]) -> bool {
    // AtonachtActivity.setHomeShortcuts: type and title, one item per two lines.
    crate::android::set_home_shortcuts(
        &items
            .iter()
            .map(|(k, t)| format!("{k}\n{t}"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[cfg(not(target_os = "android"))]
fn set(_: &[(String, &'static str)]) -> bool {
    true
}
