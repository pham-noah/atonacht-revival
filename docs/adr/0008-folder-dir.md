# ADR 0008 — Listing and writing a folder on disk

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/folder_dir.rs` → the module header

Listing and writing a folder on disk, and which of its paths this
library manages (`synced`): the local history (`objects`, `history_ops`)
reads and writes a folder through here, and the `.gitignore` block
(`atonacht_gitignore`) keeps the library's own bookkeeping out of git.
