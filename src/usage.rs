//! Telemetry, removed from both binaries in the fork's branding pass
//! (v0.1.1): settings stillName the old toggle, but nothing is ever sent.
//! These two no-ops keep the call sites compiling.

pub fn init(_cx: &mut gpui::App) {}

pub fn quitting() {}

pub fn forget() {}
