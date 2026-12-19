# ADR 0012 — Task reminders: which tasks ask to be announced, and when

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/task_reminders.rs` → the module header

Task reminders: which tasks ask to be announced, and when.

A task carries its own date, `@due(2026-12-10)`, and optionally its own hour,
`@at(18:00)`; a task with a date alone goes off at the app's reminder time.
This module is the plan and nothing else — no I/O, no clock of its own, no
notification. The app hands it every task it can see and a "now", and gets
back the reminders falling in the next `horizon` days, soonest first. Posting
them is `crate::reminders`' one loop, the same one document reminders use.

Two rules come from Atonacht's `src/lib/reminders.ts`, ported rather than
re-invented: a reminder never lands inside the quiet window (it waits for the
window to end, that day or the next morning — nothing is dropped), and only
tasks that are still open with a date remind; an overdue task is silent, as
it was there.
