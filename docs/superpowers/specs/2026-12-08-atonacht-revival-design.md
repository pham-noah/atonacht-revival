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

- **Parse** — `^(indent)([-*+]) \[([ xX])\] ?(rest)$`; skip fenced code; skip `[>]` (moved
  marker). Attributes, each optional, order-free:
  `@due(YYYY-MM-DD)`, `@at(H:MM)`, `@done(YYYY-MM-DD)`, `@status(name)`,
  `@repeat(rule)`, `!(high|med|low)`, `#tag`, `[[link]]`.
  `title` = text with those tokens stripped and whitespace collapsed.
- **Toggle** — check stamps `@done(date)`; a repeating task inserts the next occurrence
  directly below with the new `@due`, text otherwise identical. Uncheck removes `@done`.
- **Moved** — `[>]` takes a task out of every list without deleting the line.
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
by path + mtime + size. Memory-resident, rebuilt on launch. When a document is open in an
editor the index reads the **store's current text**, not the file on disk, so a view can
never show a checkbox the buffer has already changed.

**Writes** go through the store's single write path (`save_editor_since` and friends),
never a raw atomic write. The task layer is a second writer to the same file; bypassing
the store would let its block merge resurrect a line the task layer had just checked off.

## Views

Registered the same way as quiet's existing workspace views (board view is the pattern):

- **Today** — the five groups, live checkboxes, inline edit of due/priority/repeat, drag
  between groups to set a due date, carry-over banner, quick add.
- **Calendar** — month grid, tasks by `@due`, click a day → that day's note.
- **Weekly review** — the five groups, this week's completed tasks (`@done` in range), and
  the summary save described above. `weekStart` (`mon` default) drives labels here and in
  Today's header.
- **Board** — fixed **To do** and **Done** ends, the configured `kanbanColumns` in between
  (`["Doing"]` default), a `@status` matching no column folding into To do, Done filtered
  by `doneDays` (default 7, 0 = all). Drag writes `@status`. Columns are configured, not
  discovered, so an empty column stays visible.
- **Quick capture** — a small window/HUD: one line in, parsed, appended to today's note.
- **Palette** — command palette with Atonacht's actions (new daily note, go to date, open
  board, quick capture) plus quiet's existing commands.

## Daily notes, carry-over, templates

- **Path** — `<dailyDir>/YYYY-MM-DD.md`, `dailyDir` default `Daily notes`.
- **Body** — `Templates/Daily note.md` from the vault when it exists, with `{{date}}`,
  `{{long_date}}` and `{{title}}` substituted; otherwise the built-in
  `# <long date>` + `## Plan` / `## Notes` / `## Done`. `Templates/` is created **only**
  when the user creates the first daily note — never on launch.
- **Title** — the heading mirrors the date, and — unlike stock quiet — the **filename is
  not repeated as a document title** above the editor.
- **Carry-over** (`carryOver` pref `ask` | `auto` | `off`, default `ask`): unfinished tasks
  from the **most recent earlier** daily note are copied into today's `## Plan`, and those
  source lines flip `[ ]` → `[>]` in the previous file. Dismissal is remembered per date
  (`carryDismissed`). Two-file write, ordered inside one store transaction so a crash
  cannot duplicate or drop tasks.
- **Weekly review** — `Weekly reviews/<year>-W<nn>.md` (ISO week); body
  `# Weekly review YYYY-Wnn`, the week label, `## Done (n)` / `## Still open (n)` as plain
  bullets — never checkbox lines, so a review can never re-enter the task lists. Written
  only when the user saves the summary, never on open.

## Preferences

All prefs are **device-local** (the base's existing settings file), never written into the
vault: `carryOver`, `carryDismissed`, `kanbanColumns`, `boardSort`, `doneDays`,
`weekStart`, `defaultDue`, `repeatFrom`, `dailyDir`, `autoCreateDaily`, `remind`. Two
devices can differ in view settings while sharing every note — the same trade Atonacht
makes, and it keeps the vault clean for Syncthing.

## Sync

- **Syncthing** — a folder is a folder; the app must not fight it. `.quiet/` is
  device-local metadata with its own `.gitignore`, and no truth lives in it. `.stfolder`,
  `.stversions` and `.trash` are never document paths.
- **GitHub sync** — reuse `crates/core/src/remote/github.rs` + `remote/engine.rs` (written
  in the base, never wired to the UI): file-level sync over a repo, no git binary, no
  accounts.
- **Conflicts, in two places, deliberately different:**
  - *Inside the app* — a file changed on disk under an open editor: the base's existing
    block merge and in-editor conflict bar. No new merge code.
  - *Remote sync* — Syncthing/GitHub races: Atonacht-style conflict **copies**
    (`Name (sync-conflict …).md`) listed in a Conflicts view, with explicit "keep both" /
    "keep mine". Line-level; never reserialised through the writer.
  No third mechanism.

## Reminders (my call: basic in v1)

`@at(H:MM)` exists to schedule a notification, so the attribute is inert until this is
built.

- **v1** — task due reminders (pref default time, `@at` overrides, `daysBefore` 0|1),
  quiet hours that defer rather than drop (22:00→07:00 crosses midnight), stable FNV-1a
  ids so a changed plan replaces an old schedule, and a persisted "already fired" log so a
  restart does not re-announce. Toasts through the path the base already uses — verify it
  survives the cloud deletion.
- **Deferred** — the daily-plan nudge, the weekly-review nudge, `swipeRight`/`swipeLeft`.

## Non-goals for v1

Android (the vendored `gpui_android` path is proven but costs platform work), databases,
rich documents, new translations, publishing, telemetry, and **board notes** (my call:
defer — Obsidian `kanban-plugin: basic` files with columns as `##`, cards as list items,
file order as card order, `%% kanban:settings` footer; the derived `@status` board plus
quiet's whiteboards cover v1, and the vault has none today).

## Build and dev environment (verified)

- Toolchain pinned to 1.99.1 by `rust-toolchain.toml`.
- **Requires the Windows SDK resource compiler**: `build.rs` fails with "rc.exe is
  required" unless `C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64` is on
  `PATH`. Document this; it is the only onboarding trap found.
- Deps are heavy (~450 crates): cold build 38m31s, GUI-only incremental 9m33s. Keep
  `CARGO_TARGET_DIR` off the project drive (7.5 GB in debug).
- Never pipe `cargo` through `tail` without `${PIPESTATUS[0]}`: it masks the failure and a
  broken build looks like a pass.

## Testing

- Unit tests for `tasks.rs`, recurrence, carry-over and the weekly summary ported from
  Atonacht's `src/lib` cases (its 4,989 LOC of jsdom UI tests do not port; the logic ones
  do, as Rust tests).
- **Round-trip fuzz** on markdown: parse → serialise → byte compare, over a corpus that
  includes the 15-file test vault used to validate quiet-md.
- Golden tests: the real vault opens; a checkbox toggle changes exactly one line; a
  carry-over run touches exactly two files.
- Keep the base's suite green; deletions delete their tests with them.

## Milestones

1. **Prune** (1–2 wks): cloud/accounts/web-sync out, docxml demoted to importer, `.md` the
   only kind, app still runs and opens the vault.
2. **Task core** (1–1.5 wks): `tasks.rs`, `dates.rs`, `task_index.rs`, store-integrated
   writes, unit tests.
3. **Daily notes, carry-over, Today** (1.5–2 wks).
4. **Calendar, board, weekly review** (2 wks).
5. **Reminders + sync** (2 wks): toasts and the fired-log; GitHub engine wired; Syncthing
   hygiene; Conflicts view.
6. **Android** (later, 1–2 wks): Kotlin activity + packaging on top of vendored gpui.

## Open risks

- The base is 5 weeks old with 8 breaking releases in 18 versions; we fork permanently and
  own 224k LOC. Docs are ~2.5× behind the code (ARCHITECTURE.md says "90,000 lines").
- quiet's markdown writer inserts a blank line after headings on read; harmless but must
  not become a write-side change (would fight Syncthing diffs).
- Dangling `[[links]]` — resolved, not a risk: milestone 1's e2e saved a note whose link
  targets nothing with the link intact, and `store::tests::a_task_toggle_through_the_store_
  writes_the_one_line` keeps a task save working in a file that has one.
