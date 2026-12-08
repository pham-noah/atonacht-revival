# atonacht-revival — design

2026-12-08 · status: awaiting approval · base: quiet-md `51eccf4b` (MIT)

## Intent

Atonacht's brain in quiet-md's body. Atonacht's value is its **task layer on plain
markdown**: checkboxes that carry `@due`, `@done`, `@repeat`, priority and tags in the
text, indexed across the vault, feeding Today, a calendar, weekly reviews and a kanban
derived from `@status`. quiet-md's value is its **engine and its look**: a GPUI text
engine with version history, boards, tables, search, a CLI, and a UI the maintainer prefers.

So: take quiet-md, make `.md` the only document format, delete the account/cloud
machinery, and rebuild Atonacht's task semantics as a native layer. The result opens
the maintainer's existing vault (`C:\Users\you\Documents\Atonacht`) in place, keeps Syncthing and
GitHub as the sync story, and needs no server.

## The contract (non-negotiable)

1. **`.md` is the only document kind.** No DocxXML as a store. `docxml.rs` survives only
   as an importer behind a feature flag.
2. **No accounts, no cloud service.** Settings, sync and history never phone home.
3. **The file is the truth.** Every task attribute lives in the markdown line. Anything
   derived — the task index, backlinks, the full-text index, view state — is a cache that
   can be deleted and rebuilt from the vault.
4. **Files stay diffable and mergeable**: no reflow on save, no frontmatter injection,
   line-level write fidelity. quiet-md already meets this on `.md` (measured: toggling a
   checkbox changed `- [ ]` → `- [x]` and one other byte only).

## What we keep, what we delete (measured on the base)

| Area | LOC | Fate |
|---|---|---|
| `crates/core` engine (store, editor core, board, table, versions, search) | ~99,000 | keep |
| `src/` GPUI app (views, sidebar, editors, design system) | ~114,600 | keep |
| `crates/cli` (`quiet`) | ~8,800 | keep, rename |
| `src/board` (Excalidraw whiteboards) | ~7,600 | keep (not Atonacht's board; independent file kind) |
| `crates/core/src/table` (databases) | ~8,000 | keep, out of scope for v1 |
| `src/cloud` (accounts, sign-in, transfer UI) | 4,714 | **delete** |
| `crates/core/src/remote/cloud` (api, signin, local mirror) | 5,702 | **delete** |
| `crates/web-sync` (their sync protocol) | 1,386 | **delete** |
| DocxXML store path (`docxml.rs` + 272 refs in 40 files; `store.rs` 50, `markdown.rs` 105) | ~4,000 | **reduce to importer** |

The `.xml` branch is shallower than it looks: `store.rs` (10,509 LOC) has only 6
`!is_markdown(…)` guards and 19 `is_markdown(…)` calls; most docxml references are in
`markdown.rs`'s handling of constructs that only exist in `.xml` documents.

## The task layer (port of Atonacht, semantics preserved exactly)

New core module `crates/core/src/tasks.rs`, mirroring `Atonacht/src/lib/tasks.ts` line for
line in behaviour:

- **Parse** — `^(indent)([-*+]) \[([ xX])\] ?(rest)$`; skip fenced code; skip `[>]` (callout
  marker). Attributes, each optional, order-free:
  `@due(YYYY-MM-DD)`, `@at(H:MM)`, `@done(YYYY-MM-DD)`, `@status(name)`,
  `@repeat(rule)`, `!(high|med|low)`, `#tag`, `[[link]]`.
  `title` = text with those tokens stripped and whitespace collapsed.
- **Toggle** — check stamps `@done(date)`; a repeating task inserts the next occurrence
  directly below with the new `@due`, text otherwise identical. Uncheck removes `@done`.
- **Drop** — `[>]` marker: task stays in the note, leaves every list.
- **Edit** — rewrites one line in canonical order
  (`title @due @at @repeat @status !prio @done`), preserves tags and links.
- **Add** — appends under `## Plan` (creating the section if absent).
- **Group** — overdue / today / next-7-days / later / no-date, sorted by due.
- **Recurrence** (`rule`): `daily`, `weekdays`, `weekly`, `weekly:thu`,
  `monthly`, `monthly:29`, `yearly`. Monthly keeps the day-of-month; a due date on the
  month's last day means "end of every month" (so the 31st never drifts to the 28th).
- **Repeat origin** — configurable `due` (default) or `completion`.

**Index** (`crates/core/src/task_index.rs`): one incremental scan over vault files,
refreshed by the existing file watcher and by in-app edits; a per-file parse result keyed
by path + mtime + size. The index is memory-resident, rebuilt from scratch on launch.

## Views

Registered the same way as quiet's existing workspace views (board view is the pattern):

- **Today** — the five groups, checkboxes live (toggling writes the file), inline edit of
  due/priority/repeat, drag between groups to set a due date.
- **Calendar** — month grid, tasks placed by `@due`, click a day → that day's note.
- **Weekly review** — the five groups plus the week's completed tasks (`@done` in range)
  and a textarea that appends to the review note.
- **Board** — columns derived from `@status` (absent = To do), drag writes `@status`.
  Distinct from quiet's whiteboards, which stay as their own file kind.
- **Quick capture** — a small window/HUD: one line in, parsed, appended to today's note.
- **Palette** — command palette with Atonacht's actions (new daily note, go to date, open
  board, quick capture) plus quiet's existing commands.

## Daily notes and templates

Filename = date, one convention: `Daily notes/YYYY-MM-DD.md`. Body from the template
(`# Thursday, 29 October`, `## Plan`, `## Notes`, `## Done`), created on first open. The
title line mirrors the date, and — unlike stock quiet — the **filename is not repeated as
a document title** in the editor header.

## Sync

- **Syncthing** — a folder is a folder; the app just must not fight it. `.quiet/` written
  into a vault is **device-local metadata** and carries its own `.gitignore`; nothing in
  it is truth. Add: ignore `.stfolder`, `.stversions`, `.trash` as document paths (they
  already are, verify).
- **GitHub sync** — reuse `crates/core/src/remote/github.rs` + `remote/engine.rs`
  (written in the base, never wired to the UI): file-level sync over a repo, no git
  binary, no accounts. Wire it as a folder-level setting.
- **Conflicts** — `merge_file.rs` / `merge.rs` on the markdown layer: line-based
  three-way merge, conflict copies surfaced in a Conflicts view (Atonacht's behaviour).

## Non-goals for v1

Android (the vendored `gpui_android` path is proven but costs platform work), databases,
rich documents, translations beyond English + the base's existing set, publishing,
telemetry.

## Build and dev environment (verified)

- Toolchain pinned to 1.99.1 by `rust-toolchain.toml`.
- **Requires the Windows SDK resource compiler**: `build.rs` fails with "rc.exe is
  required" unless `C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64` is on
  `PATH`. Document this; it is the only onboarding trap found.
- Deps are heavy (~450 crates); put `CARGO_TARGET_DIR` off the project drive.

## Testing

- Unit tests for `tasks.rs` and recurrence ported from Atonacht's cases (its
  `src/tests` is 4,989 LOC of jsdom tests; the task/date portions port directly as Rust
  tests, the UI portions do not).
- **Round-trip fuzz** on markdown: parse → serialise → byte compare, over a corpus
  including the 15-file test vault used to validate quiet-md.
- Golden test: the real vault opens, a checkbox toggle changes exactly one line.
- Keep the base's suite green; deletions must delete their tests with them.

## Milestones

1. **Prune** (1–2 wks): cloud/accounts/web-sync out, docxml demoted to importer, `.md` the
   only kind, app still runs and opens the vault.
2. **Task core** (1 wk): `tasks.rs`, `dates.rs`, `task_index.rs`, unit tests.
3. **Today + daily notes** (1–2 wks): the view, capture, template, inline editing.
4. **Calendar + board + weekly review** (2 wks).
5. **Sync** (1–2 wks): GitHub engine wired, Syncthing hygiene, conflicts view.
6. **Android** (later, 1–2 wks): Kotlin activity + packaging on top of vendored gpui.

## Open risks

- The base is 5 weeks old with 8 breaking releases in 18 versions; we fork permanently and
  own 224k LOC. Docs are ~2.5× behind the code (ARCHITECTURE.md says "90,000 lines").
- quiet's markdown writer inserts a blank line after headings on read; harmless but must
  not become a write-side change (would fight Syncthing diffs).
- Dangling `[[links]]` are a hard error in quiet's write path; Atonacht tolerates them.
  Task lines and notes must never fail to save because a link target is missing.
