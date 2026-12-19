# ADR 0010 — The objects a library is made of

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/object.rs` → the module header

The objects a library is made of: the content-addressed format the
local history store (`crate::objects`) keeps.

Every object is named by a git-style SHA-1 over `"<kind> <length>\0"` and
its bytes, so a blob's id is `blob_sha` and a file on disk can be
compared with the cloud's without fetching it. Objects never change once
written; only garbage collection removes them.

- blob: a file's bytes; a file past `CHUNK_THRESHOLD` is not stored as
one blob but as `CHUNK_SIZE` blobs listed by a `Chunks` object, its
tree item keeping the whole file's blob id (what sync compares) and
naming the list in `chunks`.
- tree: one directory, its `Item`s sorted by name, compact JSON.
- commit: a `Commit`, compact JSON.
