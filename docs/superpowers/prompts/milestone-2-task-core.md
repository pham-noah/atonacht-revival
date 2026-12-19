# Prompt — milestone 2: task core (atonacht-revival)

Paste this into a fresh agent session that has filesystem + shell access. It assumes no
prior conversation.

---

You are a senior Rust engineer working in **`F:\atonacht-md-src`**, a private fork of
`s1dashu/atonacht-md` (`pham-noah/atonacht-revival`, MIT) — a GPUI markdown/notes app. The
project is **Atonacht rebuilt on this engine**: plain `.md` vaults, a task layer, no
accounts, no cloud.

Milestone 1 ("Prune") is done: cloud/accounts/web-sync and `convert` are gone, `.md` is the
only document kind being written, tree is clean on `m1/prune`. Read
`docs/superpowers/specs/2026-12-08-atonacht-revival-design.md` first — its **"The contract
(non-negotiable)"** governs every decision, in particular *the file is the truth* and
*no reflow on save, no injected frontmatter, line-level write fidelity*.

## Your scope: milestone 2 only (task core)

Tasks are Atonacht's, verbatim:

```text
- [ ] Water the plants @due(2026-11-06) @at(18:00) @repeat(weekly) @status(doing) !high @done(2026-11-05) #home [[Garden]]
```

1. **`crates/core/src/dates.rs`** — `YYYY-MM-DD` as a `Date`, its arithmetic, and
   `next_occurrence(due, rule)` for `daily`, `weekdays`, `weekly[:mon…sun]`, `monthly[:1…31]`,
   `yearly`. **Already written and green** (8 tests). Build on `crate::time`
   (`days_from_civil`, `civil_from_days`, `days_in_month`) — do not add a date crate.
2. **`crates/core/src/tasks.rs`** — parse, toggle, set mark, remove, edit, add, group.
   **Already written and green** (12 tests). Text-in/text-out and line-surgical: it never
   builds a document model, because a checked task must stay a one-line diff.
3. **`crates/core/src/task_index.rs`** — *your work starts here.* The Tasks screen cannot
   re-parse a whole vault on every keystroke, and the editor cannot re-parse a note on every
   frame. Model it on the cache the store already keeps for its own listing
   (`store.rs`, the `parsed: HashMap<String, (SystemTime, u64, Parsed)>` field, around line
   418): key by path, revalidate on `(mtime, size)`, and hand back `Vec<Task>`.
   - `TaskIndex::scan(&self, root) -> Vec<Task>` over every `.md` under a folder, skipping
     `.atonacht/`, `.trash/`, `.stfolder/`, `.obsidian/`, `.assets/`.
   - `TaskIndex::note(&self, path, text) -> Vec<Task>` for a document the editor already has
     open, so an unsaved buffer wins over the file.
   - Invalidate on write: a save through the store must not leave a stale entry.
   - Sorting/grouping stays in `tasks::group`; the index returns file order.
4. **Store-integrated writes** — one entry point on `Store` so the *whole app* toggles tasks
   through the same path as every other save (versions, trash, conflict records, the
   device-merge machinery). It must:
   - read the current file text (not a cached model), apply `tasks::toggle` / `edit` / `add`,
     and write **through the existing save path**, not a fresh `fs::write`;
   - keep the open document's buffer in step, so the editor does not resurrect the old line
     on the next autosave;
   - never fail because a `[[link]]` in the file points at nothing — a dangling link is
     legal in Atonacht, and a task save that refuses is a bug. (Milestone 1's e2e proved
     atonacht currently tolerates one on the markdown write path; keep it that way and add the
     test that says so.)
5. **Unit tests** beside each item, ported from Atonacht's own cases (`src/lib/tasks.ts` and
   `src/tests/lib.test.ts` in `F:\App Projects\Atonacht` — that repo is CodeGraph-guarded:
   read it with `mcp__codegraph__codegraph_explore`, never with shell reads). Where Rust's
   behaviour has to differ (Rust `str::lines` drops a trailing empty line; JS `split` does
   not), the test says why in one line.

**Not in this milestone**: any UI. No Tasks screen, no calendar, no board, no reminders, no
editor checkbox wiring. Those are milestones 3 and 4. Do not add a crate for dates,
parsing, or recurrence.

## Hard rules

- **Never touch `C:\Users\Noah\Documents\Atonacht`** (Syncthing-shared). Copy any vault to
  `%TEMP%` first. `%LOCALAPPDATA%\hermes\cache\scratch` is the scratch dir.
- **Never push to `upstream`** (`s1dashu/atonacht-md`). Branch `m2/task-core`, small commits.
- **No release, tag, version bump, export or store change.**
- Keep the base suite green. Delete a test together with the code it covers.
- Do not let the task layer write anything of its own: no `.atonacht/tasks.json`, no sidecar,
  no index that has to be rebuilt correctly for the app to be right.

## Build and verify (Windows, bash/MSYS shell)

```bash
export CARGO_TARGET_DIR=C:/Users/Noah/atonacht-target
export PATH="/c/Program Files (x86)/Windows Kits/10/bin/10.0.22621.0/x64:$PATH"
cd /f/atonacht-md-src
cargo test -p fdl_core 2>&1 | tail -30; echo "exit=${PIPESTATUS[0]}"
```

- `build.rs` panics ("rc.exe is required") without the Windows SDK `bin/x64` on `PATH`; the
  export does not survive a new shell, so repeat it per call.
- **Never trust a piped `cargo` exit code** — print `${PIPESTATUS[0]}`.
- `cargo test -p fdl_core` is ~10 minutes and the target dir is shared with the GUI build: run
  it in the background with a completion notification, not in a 600 s foreground call.

## Definition of done — evidence required, not assertion

1. `cargo test -p fdl_core` passes; state the before/after test count and name every test
   you removed.
2. A test proves the write path: toggling a task in a temp vault changes **one line**, with
   `diff -u` output in your report, and leaves the file byte-identical otherwise — CRLF
   included.
3. A test proves the index: editing a note outside the app then re-scanning returns the new
   task list (stale cache is a failure); a save through the store invalidates that note.
4. A test proves a task save with a dangling `[[link]]` in the same file succeeds.
5. `rg -n "chrono|time::OffsetDateTime|uuid|walkdir" crates/core/Cargo.toml` → nothing new
   (name anything you did add, and why the stdlib cannot do it).
6. `git status --short` is clean; `git log --oneline -n 5` shows your increments.

## Report format

Finish with: **what changed** (files, LOC, test count), **evidence** (the six items, real
output), **what surprised you** (places Atonacht's TypeScript semantics could not be carried
over literally), **what's left** (milestone 3, and anything deliberately deferred). If a gate
fails, say so plainly and stop.
