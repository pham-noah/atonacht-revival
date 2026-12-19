# ADR 0002 — Sync: one top folder against a GitHub repository

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/sync.rs` → the module header

Sync: one top folder against a GitHub repository, without git — the engine in
`fdl_core::remote` pulls, merges here and pushes one commit (`sync_design`, docs/design/sync.md).

What a folder remembers of its sync — the remote, the branch, the last commit reached, the
blob id of every file — is this computer's, kept in `<folder>/.quiet/sync/` (`.quiet` is
never uploaded but its shared parts). The sign-in is not: a token belongs to this app, not to
the folder, so it stays in the app's settings and never travels with the notes.

Everything here runs off the interface thread: one thread per sync, the result handed back
to `Workspace::sync_now`'s caller through the app.
