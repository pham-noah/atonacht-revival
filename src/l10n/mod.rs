//! Interface localization (i18n) framework: English (`en`), Korean (`ko`), Arabic (`ar`),
//! Spanish (`es`), French (`fr`), Japanese (`ja`), Turkish (`tr`), Vietnamese (`vi`),
//! Traditional Chinese (`zh-TW`) and Russian (`ru`).
//!
//! Translation tables live in per-language submodules (e.g. `src/l10n/ko.rs`) as
//! UTF-8 byte-sorted static slices looked up via binary search (`O(log n)` with
//! zero runtime allocation or hash map initialization).
//!
//! Adding a new language only requires:
//! 1. Adding a variant to `settings::Lang` and its locale mapping in `parse_locale`.
//! 2. Adding a sorted `pub const TABLE: &[(&str, &str)]` submodule and wiring it in `lookup`.
//!
//! Values may use CLDR plural forms `{name|zero:…|one:…|two:…|few:…|many:…|other:…}`:
//! `#` stands for the number the placeholder held, and an arm a language lacks falls
//! back to `other`.

pub mod ar;
pub mod es;
pub mod fr;
pub mod ja;
pub mod ko;
pub mod ru;
pub mod tr;
pub mod vi;
pub mod zh_tw;

use crate::settings::Lang;

/// `localized_format!` for a count `n`: English takes `one` when `n` is 1;
/// other languages keep using the Chinese template's translation.
#[macro_export]
macro_rules! localized_count {
    ($n:expr, $zh:literal, $one:literal, $other:literal $(, $arg:expr)* $(,)?) => {
        if $n == 1 { $crate::localized_format!($zh, $one $(, $arg)*) } else { $crate::localized_format!($zh, $other $(, $arg)*) }
    };
}

/// Whether `lang`'s strings are here: always (embedded in the binary).
#[cfg(target_family = "wasm")]
pub fn ready(_lang: Lang) -> bool {
    true
}

/// Brings `lang`'s strings: already embedded.
#[cfg(target_family = "wasm")]
pub async fn load(lang: Lang) -> bool {
    ready(lang)
}

/// Look up a translation for `key` in `lang` using binary search over a sorted static table.
pub fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let table = match lang {
        Lang::En => return None,
        Lang::Ko => ko::TABLE,
        Lang::Ar => ar::TABLE,
        Lang::Es => es::TABLE,
        Lang::Fr => fr::TABLE,
        Lang::Ja => ja::TABLE,
        Lang::Tr => tr::TABLE,
        Lang::Vi => vi::TABLE,
        Lang::ZhTw => zh_tw::TABLE,
        Lang::Ru => ru::TABLE,
    };
    table
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|i| table[i].1)
}

/// Translate a single UI key in the active interface language, falling back to English.
#[allow(dead_code)]
pub fn t(key: &str) -> &str {
    crate::settings::translate(key, crate::settings::lang())
}

/// Translate `template` in the active interface language and substitute `{name}` / `{}` placeholders.
#[allow(dead_code)]
pub fn tf(template: &str, args: &[(&str, String)]) -> String {
    let translated = crate::settings::translate(template, crate::settings::lang());
    substitute_named(translated, args)
}

fn substitute_named(template: &str, args: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut positional = 0usize;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("{{") {
            out.push('{');
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("}}") {
            out.push('}');
            rest = after;
            continue;
        }
        if let Some(after_open) = rest.strip_prefix('{')
            && let Some(end) = after_open.find('}')
        {
            let spec = &after_open[..end];
            let name = spec.split(':').next().unwrap_or("");
            let value = if name.is_empty() {
                let v = args.get(positional).map(|(_, v)| v.as_str());
                positional += 1;
                v
            } else if let Ok(idx) = name.parse::<usize>() {
                args.get(idx).map(|(_, v)| v.as_str())
            } else {
                args.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.as_str())
            };
            if let Some(v) = value {
                out.push_str(v);
            } else {
                out.push('{');
                out.push_str(spec);
                out.push('}');
            }
            rest = &after_open[end + 1..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Parsed template pieces: `literals.len() == placeholders.len() + 1`.
struct ParsedTemplate<'a> {
    literals: Vec<String>,
    /// Each placeholder's name (the part before `:`, or `None` for `{}` / `{0}`).
    placeholders: Vec<Option<&'a str>>,
}

fn parse_template(tpl: &str) -> ParsedTemplate<'_> {
    let mut literals = Vec::new();
    let mut placeholders = Vec::new();
    let mut cur = String::new();
    let mut rest = tpl;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("{{") {
            cur.push('{');
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("}}") {
            cur.push('}');
            rest = after;
            continue;
        }
        if let Some(after_open) = rest.strip_prefix('{')
            && let Some(end) = after_open.find('}')
        {
            let spec = &after_open[..end];
            let name = spec.split(':').next().unwrap_or("");
            literals.push(std::mem::take(&mut cur));
            placeholders.push((!name.is_empty()).then_some(name));
            rest = &after_open[end + 1..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        cur.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    literals.push(cur);
    ParsedTemplate {
        literals,
        placeholders,
    }
}

/// Extract runtime values from `rendered` (produced by formatting `source_tpl`)
/// and refill them into `target_tpl`. Supports positional `{}`, indexed `{0}`,
/// named `{name}` / `{name:fmt}`, consecutive placeholders `{}{}`, `{{`/`}}`, and
/// CLDR plural forms `{name|zero:…|one:…|two:…|few:…|many:…|other:…}`, where `#`
/// stands for the number the placeholder held.
pub fn format_template(
    lang: Lang,
    source_tpl: &str,
    rendered: &str,
    target_tpl: &str,
) -> Option<String> {
    let parsed = parse_template(source_tpl);
    let n = parsed.placeholders.len();
    if n == 0 {
        return Some(unescape_braces(target_tpl));
    }
    let mut rest = rendered.strip_prefix(parsed.literals[0].as_str())?;
    let last_lit = parsed.literals[n].as_str();
    rest = rest.strip_suffix(last_lit)?;

    let mut values: Vec<&str> = Vec::with_capacity(n);
    for i in 0..n {
        if i + 1 == n {
            values.push(rest);
        } else {
            let sep = parsed.literals[i + 1].as_str();
            if sep.is_empty() {
                values.push("");
            } else {
                let pos = rest.find(sep)?;
                values.push(&rest[..pos]);
                rest = &rest[pos + sep.len()..];
            }
        }
    }

    let mut out = String::with_capacity(target_tpl.len() + rendered.len());
    let mut t_rest = target_tpl;
    let mut pos_idx = 0usize;
    while !t_rest.is_empty() {
        if let Some(after) = t_rest.strip_prefix("{{") {
            out.push('{');
            t_rest = after;
            continue;
        }
        if let Some(after) = t_rest.strip_prefix("}}") {
            out.push('}');
            t_rest = after;
            continue;
        }
        if let Some(after_open) = t_rest.strip_prefix('{')
            && let Some(end) = after_open.find('}')
        {
            let spec = &after_open[..end];
            let (spec, plural) = match spec.split_once('|') {
                Some((name, forms)) => (name, Some(forms)),
                None => (spec, None),
            };
            let name = spec.split(':').next().unwrap_or("");
            let val = if name.is_empty() {
                let v = values.get(pos_idx).copied()?;
                pos_idx += 1;
                v
            } else if let Ok(idx) = name.parse::<usize>() {
                values.get(idx).copied()?
            } else if let Some(idx) = parsed.placeholders.iter().position(|p| *p == Some(name)) {
                values.get(idx).copied()?
            } else {
                let v = values.get(pos_idx).copied()?;
                pos_idx += 1;
                v
            };
            match plural.and_then(|forms| plural_arm(forms, plural_category(lang, val))) {
                Some(text) => out.push_str(&text.replace('#', val)),
                None => out.push_str(val),
            }
            t_rest = &after_open[end + 1..];
            continue;
        }
        let ch = t_rest.chars().next().unwrap();
        out.push(ch);
        t_rest = &t_rest[ch.len_utf8()..];
    }
    Some(out)
}

/// The `category:text` arm of a plural form that fits; an absent category falls back
/// to `other`.
fn plural_arm<'a>(forms: &'a str, category: &str) -> Option<&'a str> {
    let mut other = None;
    for arm in forms.split('|') {
        let Some((cat, text)) = arm.split_once(':') else {
            continue;
        };
        if cat == category {
            return Some(text);
        }
        if cat == "other" {
            other = Some(text);
        }
    }
    other
}

/// CLDR cardinal plural category of the number a placeholder held, for `lang`.
pub(crate) fn plural_category(lang: Lang, value: &str) -> &'static str {
    let n: f64 = value.trim().parse().unwrap_or(-1.0);
    if n < 0.0 || n.fract() != 0.0 {
        return "other";
    }
    let n = n as i64;
    match lang {
        Lang::Ar => {
            if n == 0 {
                "zero"
            } else if n == 1 {
                "one"
            } else if n == 2 {
                "two"
            } else {
                let m = n % 100;
                if (3..=10).contains(&m) {
                    "few"
                } else if (11..=99).contains(&m) {
                    "many"
                } else {
                    "other"
                }
            }
        }
        Lang::Fr => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        Lang::Ru => {
            let (ten, hundred) = (n % 10, n % 100);
            if ten == 1 && hundred != 11 {
                "one"
            } else if (2..=4).contains(&ten) && !(12..=14).contains(&hundred) {
                "few"
            } else {
                "many"
            }
        }
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

fn unescape_braces(s: &str) -> String {
    if !s.contains("{{") && !s.contains("}}") {
        return s.to_string();
    }
    s.replace("{{", "{").replace("}}", "}")
}

/// Map a BCP 47 / POSIX locale tag (e.g. `ko`, `ko-KR`, `ko_KR.UTF-8`, `en-US`)
/// to a supported interface language. Returns `None` for unsupported locales.
pub fn parse_locale(locale: &str) -> Option<Lang> {
    let trimmed = locale.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = trimmed.split(['.', '@']).next().unwrap_or("").trim();
    if base.is_empty() {
        return None;
    }
    let primary = base
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match primary.as_str() {
        "ko" | "kor" => Some(Lang::Ko),
        "ar" | "ara" => Some(Lang::Ar),
        "en" | "eng" => Some(Lang::En),
        "es" | "spa" => Some(Lang::Es),
        "fr" | "fra" | "fre" => Some(Lang::Fr),
        "ja" | "jpn" => Some(Lang::Ja),
        "ru" | "rus" => Some(Lang::Ru),
        "tr" | "tur" => Some(Lang::Tr),
        "vi" | "vie" => Some(Lang::Vi),
        "zh" => {
            let tag = base.to_ascii_lowercase();
            let traditional = tag.contains("hant")
                || tag.contains("-tw")
                || tag.contains("_tw")
                || tag.contains("-hk")
                || tag.contains("_hk")
                || tag.contains("-mo")
                || tag.contains("_mo");
            traditional.then_some(Lang::ZhTw)
        }
        _ => None,
    }
}

/// Detect the OS interface language, falling back to English when unsupported.
/// On Windows, queries `GetUserDefaultUILanguage()` first (`lang_id & 0x3ff == 0x12` is Korean).
pub fn system_lang() -> Lang {
    #[cfg(target_os = "windows")]
    {
        // SAFETY: GetUserDefaultUILanguage takes no pointers and returns a LANGID u16.
        let lang_id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        match lang_id & 0x3ff {
            0x12 => return Lang::Ko, // LANG_KOREAN
            0x01 => return Lang::Ar, // LANG_ARABIC
            0x09 => return Lang::En, // LANG_ENGLISH
            0x0a => return Lang::Es, // LANG_SPANISH
            0x0c => return Lang::Fr, // LANG_FRENCH
            0x11 => return Lang::Ja, // LANG_JAPANESE
            0x19 => return Lang::Ru, // LANG_RUSSIAN
            0x1f => return Lang::Tr, // LANG_TURKISH
            0x2a => return Lang::Vi, // LANG_VIETNAMESE
            0x04 => {
                // LANG_CHINESE: only the Traditional locales have a table
                if matches!(lang_id, 0x0404 | 0x0c04 | 0x1404) {
                    return Lang::ZhTw;
                }
            }
            _ => {}
        }
    }
    sys_locale::get_locales()
        .find_map(|l| parse_locale(&l))
        .unwrap_or(Lang::En)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn extract_placeholders(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s;
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("{{") {
                rest = after;
                continue;
            }
            if let Some(after) = rest.strip_prefix("}}") {
                rest = after;
                continue;
            }
            if let Some(after_open) = rest.strip_prefix('{')
                && let Some(end) = after_open.find('}')
            {
                let spec = &after_open[..end];
                let name = spec
                    .split('|')
                    .next()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("");
                out.push(name.to_string());
                rest = &after_open[end + 1..];
                continue;
            }
            let ch = rest.chars().next().unwrap();
            rest = &rest[ch.len_utf8()..];
        }
        out
    }

    fn tables() -> [(&'static str, Lang, &'static [(&'static str, &'static str)]); 9] {
        [
            ("ko", Lang::Ko, ko::TABLE),
            ("ar", Lang::Ar, ar::TABLE),
            ("es", Lang::Es, es::TABLE),
            ("fr", Lang::Fr, fr::TABLE),
            ("ja", Lang::Ja, ja::TABLE),
            ("tr", Lang::Tr, tr::TABLE),
            ("vi", Lang::Vi, vi::TABLE),
            ("zh-TW", Lang::ZhTw, zh_tw::TABLE),
            ("ru", Lang::Ru, ru::TABLE),
        ]
    }

    #[test]
    fn tables_are_strictly_sorted_and_unique() {
        for (name, lang, table) in tables() {
            assert!(!table.is_empty(), "{name} table must not be empty");
            for pair in table.windows(2) {
                let (k1, _) = pair[0];
                let (k2, _) = pair[1];
                assert!(
                    k1 < k2,
                    "{name}::TABLE is not strictly sorted: {k1:?} >= {k2:?}"
                );
            }
            for &(k, v) in table {
                assert!(!k.is_empty(), "empty key in {name}::TABLE");
                assert!(!v.is_empty(), "empty {name} translation for key: {k:?}");
                assert_eq!(lookup(lang, k), Some(v));
            }
        }
    }

    #[test]
    fn tables_share_one_key_set() {
        let keys = |table: &[(&'static str, &'static str)]| -> HashSet<&'static str> {
            table.iter().map(|(k, _)| *k).collect()
        };
        let first = keys(ko::TABLE);
        for (name, _, table) in tables() {
            let differ: Vec<_> = keys(table).symmetric_difference(&first).copied().collect();
            assert!(differ.is_empty(), "{name} and ko differ in {differ:?}");
        }
    }

    #[test]
    fn russian_values_keep_no_chinese() {
        for &(zh, value) in ru::TABLE {
            let han = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
            assert!(!value.contains(han), "{zh:?} -> {value:?}");
        }
    }

    #[test]
    fn language_codes_parse_back() {
        for lang in Lang::ALL {
            assert_eq!(parse_locale(lang.code()), Some(lang));
        }
    }

    #[test]
    fn table_placeholders_match_source_keys() {
        for (name, _, table) in tables() {
            for &(zh, value) in table {
                let mut src_ph = extract_placeholders(zh);
                let mut dst_ph = extract_placeholders(value);
                assert_eq!(
                    src_ph.len(),
                    dst_ph.len(),
                    "placeholder count mismatch in {name} for {zh:?} -> {value:?}"
                );
                let dst_is_indexed = !dst_ph.is_empty()
                    && dst_ph.iter().all(|p| p.parse::<usize>().is_ok())
                    && src_ph.iter().all(|p| p.is_empty());
                if !dst_is_indexed {
                    src_ph.sort();
                    dst_ph.sort();
                    assert_eq!(
                        src_ph, dst_ph,
                        "placeholder names mismatch in {name} for {zh:?} -> {value:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn locale_parsing_handles_bcp47_and_posix() {
        for tag in [
            "ko",
            "ko-KR",
            "ko_KR",
            "ko_KR.UTF-8",
            "KO-kr",
            "ko-Hang-KR",
            "kor",
        ] {
            assert_eq!(parse_locale(tag), Some(Lang::Ko), "{tag}");
        }
        for tag in ["en", "en-US", "en_GB.UTF-8", "EN", "en-AU@posix"] {
            assert_eq!(parse_locale(tag), Some(Lang::En), "{tag}");
        }
        for tag in ["ar", "ar-EG", "ar_SA.UTF-8", "AR", "ara", "ar-Arab-EG"] {
            assert_eq!(parse_locale(tag), Some(Lang::Ar), "{tag}");
        }
        for tag in ["es", "es-ES", "spa", "es_MX.UTF-8"] {
            assert_eq!(parse_locale(tag), Some(Lang::Es), "{tag}");
        }
        for tag in ["fr", "fr_FR.UTF-8", "fra", "fr-CA"] {
            assert_eq!(parse_locale(tag), Some(Lang::Fr), "{tag}");
        }
        for tag in ["ja", "ja-JP", "jpn", "ja_JP.UTF-8"] {
            assert_eq!(parse_locale(tag), Some(Lang::Ja), "{tag}");
        }
        for tag in ["ru", "ru-RU", "ru_RU.UTF-8", "rus"] {
            assert_eq!(parse_locale(tag), Some(Lang::Ru), "{tag}");
        }
        for tag in ["tr", "tr-TR", "tur", "tr_TR.UTF-8"] {
            assert_eq!(parse_locale(tag), Some(Lang::Tr), "{tag}");
        }
        for tag in ["vi", "vi-VN", "vie", "vi_VN.UTF-8"] {
            assert_eq!(parse_locale(tag), Some(Lang::Vi), "{tag}");
        }
        for tag in ["zh-TW", "zh_TW.UTF-8", "zh-Hant", "zh-HK", "zh-MO"] {
            assert_eq!(parse_locale(tag), Some(Lang::ZhTw), "{tag}");
        }
        for tag in ["", "   ", "zh-CN", "zh-Hans", "de-DE", "C.UTF-8", "system"] {
            assert_eq!(parse_locale(tag), None, "{tag}");
        }
    }

    #[test]
    fn format_template_handles_positional_named_consecutive_and_reordered() {
        assert_eq!(
            format_template(Lang::Ko, "共 {} 条记录", "共 42 条记录", "총 {}개 레코드"),
            Some("총 42개 레코드".into())
        );
        assert_eq!(
            format_template(
                Lang::Ko,
                "{y}年{mo}月{d}日",
                "2026年12月27日",
                "{y}년 {mo}월 {d}일"
            ),
            Some("2026년 12월 27일".into())
        );
        assert_eq!(
            format_template(
                Lang::Ko,
                "{mo}月{d}日 {h:02}:{mi:02}",
                "12月27日 09:05",
                "{mo}월 {d}일 {h:02}:{mi:02}"
            ),
            Some("12월 27일 09:05".into())
        );
        assert_eq!(
            format_template(
                Lang::Ko,
                ".base 里有 {} 项没有用上：{}{}",
                ".base 里有 2 项没有用上：foo, bar",
                ".base의 {}개 항목을 사용하지 않았습니다: {}{}"
            ),
            Some(".base의 2개 항목을 사용하지 않았습니다: foo, bar".into())
        );
        assert_eq!(
            format_template(Lang::Ko, "{} 中的 {}", "문서 中的 항목", "{1} ({0})"),
            Some("항목 (문서)".into())
        );
        assert_eq!(
            format_template(
                Lang::Ko,
                "从「{}」移动到",
                "从「Obsidian Vault」移动到",
                "‘{}’에서 이동"
            ),
            Some("‘Obsidian Vault’에서 이동".into())
        );
    }

    #[test]
    fn arabic_plural_forms_pick_the_cldr_category() {
        let tpl = "{|zero:بلا مستندات|one:مستند واحد|two:مستندان|few:# مستندات|many:# مستندًا|other:# مستند}";
        for (n, want) in [
            (0, "بلا مستندات"),
            (1, "مستند واحد"),
            (2, "مستندان"),
            (3, "3 مستندات"),
            (11, "11 مستندًا"),
            (100, "100 مستند"),
        ] {
            let rendered = format!("{n} 篇");
            assert_eq!(
                format_template(Lang::Ar, "{} 篇", &rendered, tpl).as_deref(),
                Some(want),
                "{n}"
            );
        }
        // A named count, and an arm the language lacks falling back to `other`.
        assert_eq!(
            format_template(
                Lang::Ar,
                "{n} 条回复",
                "2 条回复",
                "{n|one:رد واحد|two:ردّان|other:# رد}"
            )
            .as_deref(),
            Some("ردّان")
        );
        assert_eq!(
            format_template(Lang::Ko, "{} 篇", "7 篇", tpl).as_deref(),
            Some("7 مستند")
        );
    }

    #[test]
    fn russian_plural_forms_pick_the_cldr_category() {
        let tpl = "{|one:# документ|few:# документа|many:# документов|other:# документа}";
        for (n, want) in [
            ("0", "0 документов"),
            ("1", "1 документ"),
            ("2", "2 документа"),
            ("4", "4 документа"),
            ("5", "5 документов"),
            ("11", "11 документов"),
            ("12", "12 документов"),
            ("14", "14 документов"),
            ("21", "21 документ"),
            ("22", "22 документа"),
            ("25", "25 документов"),
            ("101", "101 документ"),
            ("111", "111 документов"),
            ("112", "112 документов"),
            ("121", "121 документ"),
            ("1.5", "1.5 документа"),
        ] {
            let rendered = format!("{n} 篇");
            assert_eq!(
                format_template(Lang::Ru, "{} 篇", &rendered, tpl).as_deref(),
                Some(want),
                "{n}"
            );
        }
        // A named count, from the table itself.
        assert_eq!(
            format_template(
                Lang::Ru,
                "{n} 条回复",
                "3 条回复",
                lookup(Lang::Ru, "{n} 条回复").unwrap()
            )
            .as_deref(),
            Some("3 ответа")
        );
    }

    /// Every count spells out all four forms, or a language's rule falls through to `other`.
    #[test]
    fn russian_plurals_have_every_form() {
        for &(zh, value) in ru::TABLE {
            for (at, _) in value.match_indices("|one:") {
                let forms = value[at..].split('}').next().unwrap_or("");
                for form in ["|few:", "|many:", "|other:"] {
                    assert!(forms.contains(form), "{form} missing for {zh:?}");
                }
            }
        }
    }

    #[test]
    fn tf_substitutes_named_and_positional_args() {
        assert_eq!(
            substitute_named(
                "‘{name}’ 폴더의 {count}개 문서",
                &[("name", "메모".into()), ("count", "3".into()),]
            ),
            "‘메모’ 폴더의 3개 문서"
        );
        assert_eq!(
            substitute_named("{} / {}", &[("a", "1".into()), ("b", "2".into())]),
            "1 / 2"
        );
    }

    #[test]
    fn tables_cover_menus_tr_and_settings_text_calls() {
        let text_pat = regex::Regex::new(r#"settings::(?:text|label)\("([^"\\]*)""#).unwrap();
        let tr_pat = regex::Regex::new(
            r#"(?:^|[^a-zA-Z0-9_])(?:tr|localized_format!)\(\s*"([^"\\]*)"\s*,\s*"([^"\\]*)""#,
        )
        .unwrap();
        let test_mod_pat = regex::Regex::new(r#"#\[cfg\(test\)\]\s*mod\s+\w+\s*\{"#).unwrap();
        fn strip_test_mods(src: &str, pat: &regex::Regex) -> String {
            let mut out = String::with_capacity(src.len());
            let mut i = 0;
            while let Some(m) = pat.find_at(src, i) {
                out.push_str(&src[i..m.start()]);
                let mut depth = 1usize;
                let mut in_str = false;
                let mut esc = false;
                let mut j = m.end();
                for (off, ch) in src[m.end()..].char_indices() {
                    if in_str {
                        if esc {
                            esc = false;
                        } else if ch == '\\' {
                            esc = true;
                        } else if ch == '"' {
                            in_str = false;
                        }
                    } else if ch == '"' {
                        in_str = true;
                    } else if ch == '{' {
                        depth += 1;
                    } else if ch == '}' {
                        depth -= 1;
                        if depth == 0 {
                            j = m.end() + off + 1;
                            break;
                        }
                    }
                }
                i = j;
            }
            out.push_str(&src[i..]);
            out
        }
        fn walk(
            dir: &std::path::Path,
            text_pat: &regex::Regex,
            tr_pat: &regex::Regex,
            test_mod_pat: &regex::Regex,
            seen: &mut HashSet<String>,
        ) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n == "l10n") {
                        continue;
                    }
                    walk(&path, text_pat, tr_pat, test_mod_pat, seen);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let body = strip_test_mods(&src, test_mod_pat);
                    for cap in text_pat.captures_iter(&body) {
                        seen.insert(cap[1].to_string());
                    }
                    for cap in tr_pat.captures_iter(&body) {
                        seen.insert(cap[1].to_string());
                    }
                }
            }
        }
        for (name, lang, _) in tables() {
            let mut missing = Vec::new();
            let mut check = |key: &str| {
                if key.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
                    && lookup(lang, key).is_none()
                {
                    missing.push(key.to_string());
                }
            };
            for item in crate::editor::menus::SLASH_ITEMS {
                check(item.label);
            }
            for item in crate::editor::menus::TURN_ITEMS {
                check(item.label);
                check(item.tip);
                if let Some(md) = item.md {
                    check(md);
                }
            }
            for group in crate::editor::menus::GROUPS {
                check(group.title);
            }
            let mut seen = HashSet::new();
            walk(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
                &text_pat,
                &tr_pat,
                &test_mod_pat,
                &mut seen,
            );
            for k in seen {
                check(&k);
            }
            missing.sort();
            missing.dedup();
            assert!(
                missing.is_empty(),
                "Missing {name} translations ({}): {:?}",
                missing.len(),
                &missing[..missing.len().min(20)]
            );
        }
    }

    #[test]
    fn every_table_key_exists_in_source() {
        fn walk(dir: &std::path::Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "l10n") {
                        walk(&path, out);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push_str(&std::fs::read_to_string(&path).unwrap());
                }
            }
        }
        let mut source = String::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        walk(&root.join("src"), &mut source);
        walk(&root.join("crates/core/src"), &mut source);
        for (name, _, table) in tables() {
            let stale: Vec<_> = table
                .iter()
                .map(|(zh, _)| *zh)
                .filter(|zh| !source.contains(&format!("\"{}\"", zh.escape_debug())))
                .collect();
            assert!(
                stale.is_empty(),
                "Stale {name}::TABLE keys not in source: {stale:#?}"
            );
        }
    }

    #[test]
    fn diagnostic_templates_translate_to_korean() {
        let out = crate::settings::diagnostic_for_lang(
            "无法清理过期回收站文档 내메모.xml：Permission denied",
            Lang::Ko,
        );
        assert!(
            out.contains("내메모.xml") && out.contains("Permission denied"),
            "{out}"
        );
        assert!(!out.contains("无法"), "{out}");
        let lock =
            crate::settings::diagnostic_for_lang("「회의록」已锁定，解锁后才能修改", Lang::Ko);
        assert!(
            lock.contains("회의록") && !lock.contains("已锁定"),
            "{lock}"
        );
    }
}
