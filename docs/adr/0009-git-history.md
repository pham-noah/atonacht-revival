# ADR 0009 — A folder's history in Git

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/git_history.rs` → the module header

A folder's history in Git (docs/design/agent-safety-net.md): each round of
an agent's changes, and each stretch of the user's own editing, is one
commit whose author says who (`provenance::Actor`); undoing one is a revert
(`revert`), itself a commit. Pure Rust (gix, no `git` on the system, no
network), so the phones build it too.

Our commits go on `refs/quiet/history/<library id>` only: never the user's
branches, HEAD, index or working tree, so a folder that is the user's own
repository keeps its state; the user's own commits are read beside ours as
history (`log`). A folder in iCloud, Dropbox, OneDrive, Google Drive or
synced by Quiet's cloud gets no `.git` inside it: its repository lives in the
app's local data (`external_dir`), history on this computer only. What goes
in: the folder's files except `.git`, `.quiet/`, what the scan never goes into
(`shown::skips_dir`), what `.gitignore` leaves out, and files over `MAX_FILE`.

> The design doc the header cited, `docs/design/agent-safety-net.md`, left main in 474359fe
> and now lives on `upstream/feat/agent-safety-net-v1`; the current design is
> `docs/design/history-and-sync.md`.
