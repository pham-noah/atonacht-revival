# Atonacht Revival — architecture decision records

Decisions moved out of the code's comments by the 2026-12-19 comment audit
(`docs/comment-audit-2026-12-19.md`). Each one is linked from a one-line pointer where the
comment used to sit:

    //! See `docs/adr/NNNN-slug.md`.

Every ADR here is the header of a module this fork wrote (`src/conflict.rs`, `src/sync.rs`,
`src/tasks_page.rs`, `src/timeline.rs`, `src/notify.rs`, `crates/core/src/tasks.rs`,
`dates.rs`, `daily.rs`, `task_index.rs`, `task_reminders.rs`, `conflict.rs`, `folder_dir.rs`,
`git_history.rs`, `object.rs`, `file_version.rs`, `remote/device.rs`, `crates/cli/src/git.rs`).
Upstream's files keep their comments as upstream wrote them, so an upstream take stays clean.

| # | Decision | Source |
|---|---|---|
| [0001](0001-conflict-bar.md) | The conflict bar: a save merged with a change made outside | `src/conflict.rs` → the module header |
| [0002](0002-github-sync.md) | Sync: one top folder against a GitHub repository | `src/sync.rs` → the module header |
| [0003](0003-tasks-page.md) | Tasks: every open task, in five buckets | `src/tasks_page.rs` → the module header |
| [0004](0004-change-timeline.md) | 改动记录: the change log in the app | `src/timeline.rs` → the module header |
| [0005](0005-conflict-records.md) | Conflict records: the outside side kept, not overwritten | `crates/core/src/conflict.rs` → the module header |
| [0006](0006-daily-notes.md) | Daily notes: the file a day starts in | `crates/core/src/daily.rs` → the module header |
| [0007](0007-civil-dates.md) | Civil dates for the task layer | `crates/core/src/dates.rs` → the module header |
| [0008](0008-folder-dir.md) | Listing and writing a folder on disk | `crates/core/src/folder_dir.rs` → the module header |
| [0009](0009-git-history.md) | A folder's history in Git | `crates/core/src/git_history.rs` → the module header |
| [0010](0010-objects.md) | The objects a library is made of | `crates/core/src/object.rs` → the module header |
| [0011](0011-task-index.md) | Every task in a vault, without re-reading the vault | `crates/core/src/task_index.rs` → the module header |
| [0012](0012-task-reminders.md) | Task reminders: which tasks ask to be announced, and when | `crates/core/src/task_reminders.rs` → the module header |
| [0013](0013-task-layer.md) | The task layer: plain Markdown checkbox lines | `crates/core/src/tasks.rs` → the module header |
| [0014](0014-device-flow.md) | Sign in with GitHub: the OAuth device flow | `crates/core/src/remote/device.rs` → the module header |
| [0015](0015-notifications.md) | System notifications, one shape for the platforms | `src/notify.rs` → the module header |
| [0016](0016-cli-git.md) | A folder's Git history from the command line | `crates/cli/src/git.rs` → the module header |
| [0017](0017-file-version.md) | One saved version of a file | `crates/core/src/file_version.rs` → the module header |
