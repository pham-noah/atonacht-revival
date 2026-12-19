# ADR 0005 — Conflict records: the outside side kept, not overwritten

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/conflict.rs` → the module header

Conflict records (docs/design/agent-safety-net.md): where a save merged with a change made
outside the app (another program, an agent, a script) and both changed the same blocks, the
record keeps the outside side instead of writing over it. A record lives only on the device
that found the conflict, in the app's data (never in the folder, so it is never synced); the
editor shows a bar over each region it names and `apply`s the person's pick, then the
record goes.

`<app data>/roots/<folder key>/conflicts/<path id>/<time>.json`, the path
id being a hash of the file's path in the folder.

> The design doc the header cited, `docs/design/agent-safety-net.md`, left main in 474359fe
> and now lives on `upstream/feat/agent-safety-net-v1`; the current design is
> `docs/design/history-and-sync.md`.
