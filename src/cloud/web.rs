//! The web client's boot and session pumps, stubbed inert: the web build is
#![allow(dead_code)]
//! not shipped by this fork.

use gpui::{App, Task};

pub fn boot() -> Task<Result<bool, String>> {
    Task::ready(Ok(false))
}

pub fn editing() {}

pub fn guides_partial() -> bool {
    false
}

pub fn seed_guides(_zh: bool) -> Result<(), String> {
    Ok(())
}

pub fn pump(_cx: &mut App) {}
