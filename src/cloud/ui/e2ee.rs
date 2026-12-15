//! The waiting-for-encryption notice, stubbed: never waiting (see `crate::cloud`).

use fdl_core::remote::cloud::status::E2ee;
use gpui::{Div, IntoElement};

pub fn waiting_note(_e: &E2ee) -> Option<Div> {
    None
}
