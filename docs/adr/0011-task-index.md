# ADR 0011 — Every task in a vault, without re-reading the vault

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/task_index.rs` → the module header

Every task in a vault, without re-reading the vault on every keystroke.

Parsing one note is cheap; parsing four thousand of them on each frame is
not, and the Tasks screen needs them all. So this keeps what
`crate::tasks::parse_tasks` returned per file, keyed by the file's stamp —
the same shape of cache the store already keeps for its own listing.

Nothing here is truth. Delete it and the tasks are still in the files; the
index only ever saves work, and a stale entry is a bug that a save, a
rescan or the next external edit clears.
