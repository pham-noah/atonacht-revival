# ADR 0006 — Daily notes: the file a day starts in

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/daily.rs` → the module header

Daily notes: the file a day starts in.

Nothing here touches the disk. A daily note is a markdown file like any
other, so the caller writes it through the store's own path — these are the
strings that path needs, and the rules that decide them.
