# ADR 0007 — Civil dates for the task layer

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/dates.rs` → the module header

Civil dates for the task layer: the `YYYY-MM-DD` strings tasks carry, their
arithmetic, and when a repeating task falls due next.

A task's date is text in the file (`@due(2026-11-06)`), so this module is
string-in, string-out; nothing here reads the clock unless asked. The
calendar itself is `crate::time`, which already knows the civil-date
algorithms.
