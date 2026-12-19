# ADR 0014 — Sign in with GitHub: the OAuth device flow

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `crates/core/src/remote/device.rs` → the module header

"Sign in with GitHub" for sync: the OAuth device flow (docs/design/sync.md §2.2).

The app asks GitHub for a code, shows it and opens `github.com/login/device`; the person
approves in the browser; the app polls until GitHub hands back a token. No pasting, no
token expiry to manage (a GitHub App's user token refreshes itself), and the client id
below is public by design — the device flow needs no secret.

The client id is blank until the maintainer registers the app (docs/design/sync-setup.md).
Blank means the button says so and does nothing; a filled one turns the whole flow on.
