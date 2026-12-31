//! The 开始指南 built into the binaries (shared-mock/library, built by
//! shared-mock/guides/build.py; crates/core/build.rs embeds it): the app seeds
//! a new library with them (its `guides.rs`), and 导入最新的开始指南 in the
//! app and `atonacht guide import` put them into a folder of their own
//! (`Store::import_guides`).

include!(concat!(env!("OUT_DIR"), "/guides.rs"));
/// The Simplified Chinese guides (`build.py --lang zh`): documents and index
/// only, the images are the English library's.
pub mod zh {
    include!(concat!(env!("OUT_DIR"), "/guides_zh.rs"));
}

/// Korean documents, emitted only when the complete guide bundle was generated.
pub mod ko {
    include!(concat!(env!("OUT_DIR"), "/guides_ko.rs"));
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GuideLanguage {
    English,
    SimplifiedChinese,
    Korean,
}

impl GuideLanguage {
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::SimplifiedChinese => "zh",
            Self::Korean => "ko",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "en" => Some(Self::English),
            "zh" => Some(Self::SimplifiedChinese),
            "ko" | "ko-kr" => Some(Self::Korean),
            _ => None,
        }
    }
}

/// An incomplete Korean guide bundle falls back as a whole; never mix
/// English pages into a partly translated Korean library.
pub fn available_language(requested: GuideLanguage) -> GuideLanguage {
    let (_, zh, ko) = bundled();
    select_language(requested, !zh.is_empty(), !ko.is_empty())
}

fn select_language(requested: GuideLanguage, zh: bool, ko: bool) -> GuideLanguage {
    match requested {
        GuideLanguage::SimplifiedChinese if zh => GuideLanguage::SimplifiedChinese,
        GuideLanguage::Korean if ko => GuideLanguage::Korean,
        _ => GuideLanguage::English,
    }
}

/// Where the guides keep their pictures and attachments, from the library's top.
pub const ASSETS: &str = ".assets/guides/";

/// Compatibility API: existing callers can still choose English or Simplified Chinese.
pub fn files(chinese: bool) -> Vec<(&'static str, &'static [u8])> {
    files_for(if chinese {
        GuideLanguage::SimplifiedChinese
    } else {
        GuideLanguage::English
    })
}

/// Localized documents plus the shared English bundle's assets.
pub fn files_for(requested: GuideLanguage) -> Vec<(&'static str, &'static [u8])> {
    let (en, zh, ko) = bundled();
    let en = en
        .iter()
        .chain(PICTURES.get().map_or(&[][..], Vec::as_slice));
    let local = match select_language(requested, !zh.is_empty(), !ko.is_empty()) {
        GuideLanguage::English => return en.copied().collect(),
        GuideLanguage::SimplifiedChinese => zh,
        GuideLanguage::Korean => ko,
    };
    local
        .iter()
        .chain(en.filter(|(n, _)| n.starts_with(".assets/")))
        .copied()
        .collect()
}

type Files = Vec<(&'static str, &'static [u8])>;
/// The web build's words, which come on their own (the app's guides.bin): empty until then.
static LATE: std::sync::OnceLock<(Files, Files, Files)> = std::sync::OnceLock::new();
pub fn set_late(en: Files, zh: Files) {
    set_late_for(en, zh, Vec::new());
}
pub fn set_late_for(en: Files, zh: Files, ko: Files) {
    let _ = LATE.set((en, zh, ko));
}
/// …their pictures later still (the app's assets-late.bin; its guides.bin brings the words).
static PICTURES: std::sync::OnceLock<Files> = std::sync::OnceLock::new();
pub fn set_pictures(p: Files) {
    let _ = PICTURES.set(p);
}
/// One of the guides' pictures by its path from the library's top, once here (`set_pictures`).
pub fn picture(rel: &str) -> Option<&'static [u8]> {
    PICTURES
        .get()?
        .iter()
        .find(|(n, _)| *n == rel)
        .map(|(_, b)| *b)
}
fn bundled() -> (
    &'static [(&'static str, &'static [u8])],
    &'static [(&'static str, &'static [u8])],
    &'static [(&'static str, &'static [u8])],
) {
    LATE.get()
        .map_or((FILES, zh::FILES, ko::FILES), |(en, zh, ko)| {
            (en.as_slice(), zh.as_slice(), ko.as_slice())
        })
}

/// The folder an import makes, by the guides' language (the app's other
/// languages name it through their own tables).
pub fn folder_name(chinese: bool) -> &'static str {
    if chinese {
        "Atonacht 指南"
    } else {
        "Atonacht Guide"
    }
}

/// Name corresponding to the actually selected document bundle.
pub fn folder_name_for(requested: GuideLanguage) -> &'static str {
    match available_language(requested) {
        GuideLanguage::English => folder_name(false),
        GuideLanguage::SimplifiedChinese => folder_name(true),
        GuideLanguage::Korean => "Atonacht 가이드",
    }
}

#[cfg(test)]
mod locale_tests {
    use super::*;

    #[test]
    fn selection_never_uses_a_missing_localized_bundle() {
        assert_eq!(
            GuideLanguage::from_code("ko-KR"),
            Some(GuideLanguage::Korean)
        );
        assert_eq!(GuideLanguage::from_code("zh-TW"), None);
        assert_eq!(
            GuideLanguage::from_code("zh"),
            Some(GuideLanguage::SimplifiedChinese)
        );
        assert_eq!(GuideLanguage::Korean.code(), "ko");
        assert_eq!(
            select_language(GuideLanguage::Korean, true, false),
            GuideLanguage::English
        );
        assert_eq!(
            select_language(GuideLanguage::Korean, true, true),
            GuideLanguage::Korean
        );
        assert_eq!(
            select_language(GuideLanguage::SimplifiedChinese, false, true),
            GuideLanguage::English
        );
        assert_eq!(
            select_language(GuideLanguage::SimplifiedChinese, true, true),
            GuideLanguage::SimplifiedChinese
        );
        assert_eq!(
            select_language(GuideLanguage::English, true, true),
            GuideLanguage::English
        );
    }

    #[test]
    fn legacy_file_selection_stays_compatible() {
        assert_eq!(files(false), files_for(GuideLanguage::English));
        assert_eq!(files(true), files_for(GuideLanguage::SimplifiedChinese));
        if ko::FILES.is_empty() {
            assert_eq!(files_for(GuideLanguage::Korean), files(false));
            assert_eq!(folder_name_for(GuideLanguage::Korean), folder_name(false));
        } else {
            assert_eq!(
                available_language(GuideLanguage::Korean),
                GuideLanguage::Korean
            );
            let expected: Vec<_> = ko::FILES
                .iter()
                .chain(
                    FILES
                        .iter()
                        .filter(|(name, _)| name.starts_with(".assets/")),
                )
                .copied()
                .collect();
            assert_eq!(files_for(GuideLanguage::Korean), expected);
            assert_eq!(folder_name_for(GuideLanguage::Korean), "Atonacht 가이드");
            assert!(
                files_for(GuideLanguage::Korean)
                    .iter()
                    .all(|(name, _)| *name != ".guide-language")
            );
        }
    }
}
