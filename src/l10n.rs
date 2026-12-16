//! Interface language: English only. The per-language tables were removed
//! (2026-12-16); `tr` always takes its English arm, so no translation
//! lookup remains. `ready`/`load` stay as the always-ready stubs their
//! callers (settings apply, web boot) still await.
use crate::settings::Lang;

/// `localized_format!` for a count `n`: English takes `one` when `n` is 1;
/// other languages keep using the Chinese template's translation.
#[macro_export]
macro_rules! localized_count {
    ($n:expr, $zh:literal, $one:literal, $other:literal $(, $arg:expr)* $(,)?) => {
        if $n == 1 { $crate::localized_format!($zh, $one $(, $arg)*) } else { $crate::localized_format!($zh, $other $(, $arg)*) }
    };
}

/// Whether `lang`'s strings are here: always (there are none to load).
#[cfg(target_family = "wasm")]
pub fn ready(_lang: Lang) -> bool {
    true
}

/// Brings `lang`'s strings: nothing to bring. False if they couldn't come.
#[cfg(target_family = "wasm")]
pub async fn load(lang: Lang) -> bool {
    ready(lang)
}
