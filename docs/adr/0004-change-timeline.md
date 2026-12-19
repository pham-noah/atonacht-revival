# ADR 0004 — 改动记录: the change log in the app

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/timeline.rs` → the module header

改动记录 in the app (docs/design/agent-safety-net.md): the question 「用 Git 记录这个文件夹的改动？」
after an agent wrote to a folder nobody answered for, the user's own edits committed as 「你」 once
the typing stops a while, the page that lists each round with 撤回这次改动, the bars for a revert's
files changed again since, and a save that merged a change made outside.
The history itself is `fdl_core::git_history`; this file only asks, schedules and shows.

> The design doc the header cited, `docs/design/agent-safety-net.md`, left main in 474359fe
> and now lives on `upstream/feat/agent-safety-net-v1`; the current design is
> `docs/design/history-and-sync.md`.
