# ADR 0003 — Tasks: every open task, in five buckets

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/tasks_page.rs` → the module header

Tasks: every open task in every note of the open folders, in five buckets.

This page invents nothing about a task — `fdl_core::tasks` parses the lines and
`fdl_core::tasks::group` sorts them into overdue / today / this week / later /
no date. Ticking one goes through the store's own `toggle_task`, the same call
the CLI makes, so `@done(…)` is stamped and `@repeat` rolls over exactly once.
