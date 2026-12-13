//! Daily notes: the file a day starts in.
//!
//! Nothing here touches the disk. A daily note is a markdown file like any
//! other, so the caller writes it through the store's own path — these are the
//! strings that path needs, and the rules that decide them.

use crate::dates::Date;

/// Where daily notes live unless the pref says otherwise.
pub const DEFAULT_DIR: &str = "Daily notes";

/// `<dailyDir>/YYYY-MM-DD.md`, with or without a trailing slash on the dir.
pub fn path(dir: &str, date: Date) -> String {
    let dir = dir.trim_end_matches(['/', '\\']);
    if dir.is_empty() {
        format!("{date}.md")
    } else {
        format!("{dir}/{date}.md")
    }
}

/// `2026-12-09.md` → the date, for a file found by looking at the folder.
pub fn date_of(name: &str) -> Option<Date> {
    Date::parse(name.strip_suffix(".md")?)
}

/// The built-in body, used when the vault has no `Templates/Daily note.md`.
///
/// The heading mirrors the date. There is no second title above it: the file
/// name already says the day, and repeating it in the document doubles every
/// first line in the note list.
pub fn body(date: Date) -> String {
    format!("# {}\n\n## Plan\n\n## Notes\n\n## Done\n", date.long())
}

/// Substitute the three tokens a daily template may use. Anything else that
/// looks like `{{…}}` is left alone: it may be deliberate, and a template is a
/// text file people edit.
pub fn fill(template: &str, date: Date) -> String {
    template
        .replace("{{date}}", &date.to_string())
        .replace("{{long_date}}", &date.long())
        .replace("{{title}}", &date.long())
}

/// What a new day's note should contain: the vault's template when it exists,
/// the built-in body otherwise.
pub fn new_note(date: Date, template: Option<&str>) -> String {
    match template {
        Some(t) => fill(t, date),
        None => body(date),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i64, m: u32, d: u32) -> Date {
        Date::new(y, m, d)
    }

    #[test]
    fn a_day_is_a_file_named_after_it() {
        assert_eq!(
            path("Daily notes", day(2026, 12, 9)),
            "Daily notes/2026-12-09.md"
        );
        assert_eq!(
            path("Daily notes/", day(2026, 12, 9)),
            "Daily notes/2026-12-09.md"
        );
        assert_eq!(path("", day(2026, 12, 9)), "2026-12-09.md");
        assert_eq!(date_of("2026-12-09.md"), Some(day(2026, 12, 9)));
        assert_eq!(date_of("2026-12-09.txt"), None);
        assert_eq!(date_of("Plan.md"), None);
    }

    #[test]
    fn the_built_in_body_is_the_day_and_three_sections() {
        let body = body(day(2026, 12, 9));
        assert_eq!(body.lines().next().unwrap(), "# Wednesday, 9 December");
        assert!(body.contains("\n## Plan\n"));
        assert!(body.contains("\n## Notes\n"));
        assert!(body.contains("\n## Done\n"));
        assert!(body.ends_with('\n'));
        // No document title above the heading: the file name is the title.
        assert_eq!(body.lines().filter(|l| l.starts_with("# ")).count(), 1);
    }

    #[test]
    fn a_template_fills_three_tokens_and_leaves_the_rest() {
        let t = "# {{long_date}}\n\n## Plan\n\n## Notes\n\n- {{date}} {{title}} {{nope}}\n";
        let out = fill(t, day(2026, 1, 5));
        assert!(out.starts_with("# Monday, 5 January"));
        assert!(out.contains("- 2026-01-05 Monday, 5 January {{nope}}"));
        // An existing template wins over the built-in body.
        assert_eq!(new_note(day(2026, 1, 5), Some(t)), out);
        assert_eq!(new_note(day(2026, 1, 5), None), body(day(2026, 1, 5)));
    }
}
