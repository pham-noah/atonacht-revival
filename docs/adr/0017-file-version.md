# ADR 0017 — One saved version of a file

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/file_version.rs` → the module header

One saved version of a file: its commit and blob in the local history
(`crate::objects`), newest first where a list is built.
