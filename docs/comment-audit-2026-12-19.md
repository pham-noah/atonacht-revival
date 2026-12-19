# Atonacht Revival — comment audit, 2026-12-19

The workspace comment-audit rule applied to this repo: what the comments are, the
tautologies cut, the stale design-doc reference fixed, 17 module headers moved to
`docs/adr/`, and a comment-line ratchet over the fork's own files.

## The numbers

`comment_audit.py src crates/core crates/cli crates/cli-shim tests build.rs --repo .`:

| | files | lines | comment units | comment lines | share of lines |
|---|---|---|---|---|---|
| before | 514 | 425,883 | 19,686 (2 blocks, 19,684 line threads) | 32,499 | 7.6 % |
| after | 514 | 425,747 | 19,676 (2 blocks, 19,674 line threads) | 32,363 | 7.6 % |

Two owners in one tree:

| owner | files | units | comment lines |
|---|---|---|---|
| this fork's own files | 18 | 762 → 752 | 1,252 → 1,116 |
| upstream's files | 494 | 18,924 | 31,247 |

96.1 % of the comment lines are upstream's.

## What the comments are

### The fork's own files — reviewed in full (18 files, 762 units)

- **Decision Record — 752 of 762** — the 547 the tool already called decisions, plus 152 of
  the 161 tautology candidates, 52 of the 53 stale candidates and the 1 excuse candidate that
  the review kept. The codebase is the same terse rationale style as Kairn: measured numbers,
  the failure each line prevents.
- **Tautology — 9 cut:**
  - `src/conflict.rs` — "Where a bar goes." over `pub enum Place`
  - `src/sync.rs` — "One folder's sync, now." over `pub(crate) fn sync_now_at(...)`
  - `src/timeline.rs` — "「用 Git 记录这个文件夹的改动？」 (an `AlertDialog`)." over `render_history_ask`
  - `crates/core/src/conflict.rs` — "Writes a record; returns its file." over `save(...) -> Result<PathBuf>`
  - `crates/core/src/dates.rs` — "Local today." over `pub fn today() -> Self`
  - `crates/core/src/folder_dir.rs` — "What a sync did." over `pub struct Outcome`
  - `crates/core/src/folder_dir.rs` — "Which side a clash went to." over `enum Side { Ours, Theirs }`
  - `crates/core/src/remote/device.rs` — "Whether the sign-in button can run at all." over `pub fn available() -> bool`
  - `crates/core/src/tasks.rs` — "Removing takes the line and nothing else." over `remove(...)`'s assert
- **Stale — 1 fixed:** five of the moved headers cited `docs/design/agent-safety-net.md`,
  which left main with the Git history in 474359fe and now lives on
  `upstream/feat/agent-safety-net-v1`. Each of the five ADRs carries a note saying so and
  pointing at `docs/design/history-and-sync.md`, the current design. The other 52 stale
  candidates are placeholder paths (`<folder>/.quiet/sync/`, `owner/name`, …) and real files.
- **Excuse — 0.** No TODO / FIXME / HACK / XXX comment anywhere: the 31 grep matches are test
  fixtures (a task whose text is "TODO") and a table column header. The tool's 48 "excuse"
  candidates are prose uses of "temporary" and "for now".

### Upstream's files — left alone (494 files, 18,924 units, 31,247 comment lines)

Upstream's comments are upstream's to change. The fork keeps taking their releases
(0.2.12, 0.2.13), and rewriting their comments in this tree would make every take conflict.
The tool's candidates there — 4,653 short `///` lines, 680 unresolved backticked names,
47 "for now" — were not acted on and are not counted by the ratchet.

## The ADR move — 17 ADRs in `docs/adr/`

The fork modules' headers are the decisions of the revival work, one per module: each moved
to `docs/adr/NNNN-<slug>.md` (index: `docs/adr/README.md`) and replaced in the code by one
line, `//! See \`docs/adr/NNNN-slug.md\`.`

| ADR | Decision | Source |
|---|---|---|
| [0001](adr/0001-conflict-bar.md) | The conflict bar: a save merged with a change made outside | `src/conflict.rs` |
| [0002](adr/0002-github-sync.md) | Sync: one top folder against a GitHub repository | `src/sync.rs` |
| [0003](adr/0003-tasks-page.md) | Tasks: every open task, in five buckets | `src/tasks_page.rs` |
| [0004](adr/0004-change-timeline.md) | 改动记录: the change log in the app | `src/timeline.rs` |
| [0005](adr/0005-conflict-records.md) | Conflict records: the outside side kept, not overwritten | `crates/core/src/conflict.rs` |
| [0006](adr/0006-daily-notes.md) | Daily notes: the file a day starts in | `crates/core/src/daily.rs` |
| [0007](adr/0007-civil-dates.md) | Civil dates for the task layer | `crates/core/src/dates.rs` |
| [0008](adr/0008-folder-dir.md) | Listing and writing a folder on disk | `crates/core/src/folder_dir.rs` |
| [0009](adr/0009-git-history.md) | A folder's history in Git | `crates/core/src/git_history.rs` |
| [0010](adr/0010-objects.md) | The objects a library is made of | `crates/core/src/object.rs` |
| [0011](adr/0011-task-index.md) | Every task in a vault, without re-reading the vault | `crates/core/src/task_index.rs` |
| [0012](adr/0012-task-reminders.md) | Task reminders: which tasks ask to be announced, and when | `crates/core/src/task_reminders.rs` |
| [0013](adr/0013-task-layer.md) | The task layer: plain Markdown checkbox lines | `crates/core/src/tasks.rs` |
| [0014](adr/0014-device-flow.md) | Sign in with GitHub: the OAuth device flow | `crates/core/src/remote/device.rs` |
| [0015](adr/0015-notifications.md) | System notifications, one shape for the platforms | `src/notify.rs` |
| [0016](adr/0016-cli-git.md) | A folder's Git history from the command line | `crates/cli/src/git.rs` |
| [0017](adr/0017-file-version.md) | One saved version of a file | `crates/core/src/file_version.rs` |

17 header blocks out (144 comment lines), 17 pointer lines in, 9 tautology lines cut: the
tree went 425,883 → 425,747 lines. `src/timeline.rs`'s two inner attributes stay in place
(the pointer sits above them, no blank line — rustfmt-clean).

## The ratchet

`scripts/comment_ratchet.py` counts comment lines per fork file (the same scan as the audit
tool, inline) and fails when a file goes above `scripts/comment-baseline.json`:

- `scripts/comment-baseline.json` — 18 fork files, 1,116 comment lines; the 598 upstream
  paths in scope are listed and left out.
- Wired into a new workflow, `.github/workflows/comment-ratchet.yml` (push to `main` /
  `m2/task-core`, `pull_request`, manual), `python3 scripts/comment_ratchet.py`. A new file
  rather than an edit to `ci.yml`: upstream owns that one.
- `--write` lowers the baseline to the tree (used for this commit: 1,252 → 1,116).
- A new fork file that carries comments fails until `--write` adds it; upstream files are
  never counted.

## Verified

- `cargo check -p fdl_core --lib` (CARGO_TARGET_DIR `C:/Users/you/quiet-target`): `Finished
  dev profile in 1m 27s`, exit 0.
- `cargo check -p atonacht --bins`: `Finished dev profile in 33.72s`, exit 0. Its build script
  needs the Windows SDK `rc.exe` on PATH (first run died there, not in the code).
- `rustfmt --edition 2024 --check` on the 17 edited files: exit 0 (parses all of them; one
  blank line after the timeline pointer removed to keep it clean).
- `python3 scripts/comment_ratchet.py` → `comment ratchet: pass - 18 fork files, 1116 comment
  lines, none above its baseline`; a probe `//` line added to `src/notify.rs` fails it
  (`7 comment lines, baseline 6`), and it passes again once reverted.
- `comment_audit.py` after: 514 files, 425,747 lines, 19,676 units, 32,363 comment lines
  (7.6 %).
