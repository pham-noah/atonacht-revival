//! See `docs/adr/0015-notifications.md`.

/// Post `title` and `body`; returns at once (the showing does not hold the caller).
pub fn post(title: &str, body: &str) {
    post_note(title, body, None);
}

/// The same, offering `note`: tapping the notification opens that note afterwards.
pub fn post_note(title: &str, body: &str, note: Option<String>) {
    #[cfg(target_os = "windows")]
    {
        // The tray balloon (src/toast.rs); it runs on a thread of its own for its ten seconds.
        crate::toast::post_note(title, body, note);
    }
    #[cfg(target_os = "macos")]
    {
        let (title, body) = (title.to_string(), body.to_string());
        std::thread::spawn(move || {
            let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
            let script = format!(
                "display notification \"{}\" with title \"{}\"",
                q(&body),
                q(&title)
            );
            let _ = std::process::Command::new("osascript")
                .arg("-e")
                .arg(script)
                .status();
        });
        let _ = note;
    }
    #[cfg(target_os = "android")]
    {
        // The Activity's NotificationManager: a channel, a tap that comes back as that note.
        crate::android::notify(title, body, note.as_deref());
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android")))]
    {
        eprintln!(
            "notification: {title} / {body}{}",
            note.map(|n| format!(" ({n})")).unwrap_or_default()
        );
    }
}

/// The note whose notification was tapped since the last call, where the platform can tell.
pub fn take_clicked() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        crate::toast::take_clicked()
    }
    #[cfg(target_os = "android")]
    {
        crate::android::take_notification_click()
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        None
    }
}
