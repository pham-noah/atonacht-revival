# ADR 0015 — System notifications, one shape for the platforms

- Status: accepted
- Date: 2026-12-19 (recorded; the decision predates it)
- Moved from: `src/notify.rs` → the module header

System notifications, one shape for the platforms that have them: a reminder's balloon, a sync
message. Each platform says it its own way — the tray balloon on Windows (`toast.rs`), Notification
Center through `osascript` on macOS, the Activity's `NotificationManager` on Android — and a
click hands back the note it offered where the platform can carry one (`take_clicked`).
