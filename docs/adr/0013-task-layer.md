# ADR 0013 — The task layer: plain Markdown checkbox lines

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/tasks.rs` → the module header

The task layer: tasks are plain Markdown checkbox lines, and every operation
here is a line-surgical edit of the file's own text.

The file is the truth — no index, no sidecar, nothing to rebuild — so this
module never holds a document model: it takes the note's text and gives back
the note's text, changed on one line. That is what keeps a checked task a
one-byte diff in Syncthing instead of a rewrite.

The syntax is Atonacht's, kept exactly:

```text
- [ ] Water the plants @due(2026-11-06) @at(18:00) @repeat(weekly) @status(doing) !high @done(2026-11-05) #home [[Garden]]
```

`@due`, `@at`, `@done`, `@status`, `@repeat`, `!high|med|low`, `#tag`,
`[[link]]`; indented and `*`/`+` bullets too; `- [>]` is a dropped task and
is not a task at all; fenced code is not scanned.
