# Prompt — milestone 1: prune (atonacht-revival)

Paste this into a fresh agent session that has filesystem + shell access. It assumes no
prior conversation.

---

You are a senior Rust engineer working in **`F:\atonacht-md-src`**, a private fork of
`s1dashu/atonacht-md` (`pham-noah/atonacht-revival`, base commit `51eccf4b`, MIT) — a GPUI
markdown/notes app, 224k LOC Rust. The project is turning it into **Atonacht rebuilt on
this engine**: plain `.md` vaults, a task layer, **no accounts, no cloud service**.

**Read first, in this order:**

1. `docs/superpowers/specs/2026-12-08-atonacht-revival-design.md` — the approved design.
   Its "The contract (non-negotiable)" section governs every decision you make.
2. `crates/core/src/store.rs` — the document store (`is_markdown`, `save_editor_since`,
   the `.xml` branches).
3. `crates/core/src/markdown.rs` and `crates/core/src/docxml.rs` — the two format paths.

## Your scope: milestone 1 only ("Prune")

Make `.md` the only document kind and remove the account/cloud machinery. Concretely:

1. **Delete** `src/cloud` (4,714 LOC), `crates/core/src/remote/cloud` (5,702 LOC) and
   `crates/web-sync` (1,386 LOC), plus every reference that reaches them from
   `src/app.rs`, `src/sidebar.rs`, `src/transfer.rs`, `src/main.rs`, the settings UI, the
   CLI (`crates/cli`), and `Cargo.toml` (workspace members included). Accounts, sign-in,
   the cloud sync UI and the transfer flow must all be gone, not hidden behind a flag.
2. **Demote DocxXML**: `.xml` stops being a document kind. `docxml.rs` stays only as an
   *importer* behind a feature flag; `store.rs`'s `.xml` write path, `convert()` and the
   `is_markdown` guards that exist only to fork behaviour disappear. Markdown-only
   constructs that `markdown.rs` handles *because* of `.xml` documents (272 refs across 40
   files; 105 in `markdown.rs`, 50 in `store.rs`) go with them.
3. **Keep everything else working**: editing, save fidelity, version history, search,
   boards (Excalidraw whiteboards), tables, the CLI.

**Not in this milestone**: the task layer, Today/Calendar/Board views, reminders, sync
wiring, UI changes of any kind. Do not start them.

## Hard rules

- **Never touch `C:\Users\Noah\Documents\Atonacht`.** For any runtime test, copy a vault to
  `%TEMP%` first. That folder is Syncthing-shared and was already polluted once by an app
  that auto-adopted it; the test for this milestone is that the app opens a *copy* and
  writes back byte-identically apart from your intended edit.
- **Never push to `upstream`** (`s1dashu/atonacht-md`). Work on a branch `m1/prune`, commit in
  small logical increments, push to `origin` only if asked.
- **No release, tag, version bump, export or store change.** None.
- Deletions delete their tests with them; do not leave `#[ignore]`d or commented-out code.
- If a deletion cascades further than this brief implies (e.g. the editor core or the
  index turns out to depend on `.xml` block kinds), **stop and report** rather than
  redesigning the engine unasked.

## Build and verify (Windows, bash/MSYS shell)

```bash
export CARGO_TARGET_DIR=C:/Users/Noah/atonacht-target
export PATH="/c/Program Files (x86)/Windows Kits/10/bin/10.0.22621.0/x64:$PATH"
cd /f/atonacht-md-src

cargo build -p atonacht_md 2>&1 | tail -20; echo "exit=${PIPESTATUS[0]}"
export PATH="/c/Program Files (x86)/Windows Kits/10/bin/10.0.22621.0/x64:$PATH"
cargo test -p fdl_core 2>&1 | tail -30; echo "exit=${PIPESTATUS[0]}"
```

- `build.rs` panics with "rc.exe is required" unless the Windows SDK `bin/x64` directory is
  on `PATH` (above). The `PATH` export does not survive a new shell — repeat it per call.
- The toolchain is pinned to 1.99.1 by `rust-toolchain.toml`; let rustup fetch it.
- Cold build 38m31s, GUI incremental ~9m33s, ~450 crates, 7.5 GB of target dir. Budget for
  it; do not conclude a build is broken before it has run several minutes.
- **Never trust a piped `cargo` exit code** — `| tail` returns tail's status. Always print
  `${PIPESTATUS[0]}`.

## Definition of done — evidence required, not assertion

Report each with the actual command output:

1. `cargo build -p atonacht_md` exits 0, `atonacht_md.exe` exists and is newer than your last
   edit.
2. `cargo test -p fdl_core` passes; state before/after test counts and account for every
   test removed (it should equal the tests belonging to deleted modules).
3. `rg -i "src/cloud|remote/cloud|web-sync|signin|account" --type rust -g '!target'` returns
   nothing that is live code (a changelog or a comment is fine — say which).
4. The app **runs**: launch `atonacht_md.exe` against a `%TEMP%` copy of a small vault, open a
   note, toggle one checkbox, close. Prove the file changed in exactly the intended way
   with `sha256sum` before/after and `diff -u`.
5. `git log --oneline` shows your increments, and `git diff --stat 51eccf4b` shows net
   negative LOC of roughly the 11.8k you were asked to remove.

## Report format

Finish with: **what changed** (files/modules, net LOC), **evidence** (the five items above,
with real output), **what surprised you** (anything the design got wrong), **what's left**
(next milestone, and any work you deliberately deferred). If any gate failed, say so plainly
and stop — a partial prune that still builds beats a complete one that doesn't.
