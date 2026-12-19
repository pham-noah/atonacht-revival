# ADR 0001 — The conflict bar: a save merged with a change made outside

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/conflict.rs` → the module header

The conflict bar: a save merged the page with a change made outside it — another app, an
agent, a script, the command line (`Store::save_editor_since`, docs/design/agent-safety-net.md).
Where both changed the same blocks the page keeps this side's and a bar sits over them —
这一段在 <谁> 上也改过 — with 保留我的 / 用 <谁> 的 / 都保留, and a fold showing the other side.
Nothing is lost by leaving it: the bar stays until a pick. The pick goes to
`Workspace::resolve_conflict`, which applies it to the file and drops the record; the page
then reloads from the file like any outside change. The other way round, where this side's
blocks were the ones replaced: 这里换成了 <谁> 的修改, with 知道了 / 恢复我的 / 都保留.

Records live only on this computer, in the app's data (never in the folder, so it is never
synced): `<data>/roots/<folder key>/conflicts/<path id>/<time>.json` (`fdl_core::conflict`).

> The design doc the header cited, `docs/design/agent-safety-net.md`, left main in 474359fe
> and now lives on `upstream/feat/agent-safety-net-v1`; the current design is
> `docs/design/history-and-sync.md`.
