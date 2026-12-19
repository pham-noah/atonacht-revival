# ADR 0016 — A folder's Git history from the command line

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/cli/src/git.rs` → the module header

A folder's Git history from the command line (docs/design/agent-safety-net.md):
`atonacht-cli git on|off|always on|off|status`, `atonacht-cli log [DOC]`, `atonacht-cli revert COMMIT`.
The recording itself happens in `Session::commit`.

> The design doc the header cited, `docs/design/agent-safety-net.md`, left main in 474359fe
> and now lives on `upstream/feat/agent-safety-net-v1`; the current design is
> `docs/design/history-and-sync.md`.
