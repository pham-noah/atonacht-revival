//! The gallery's Sync page: GitHub sync lives in the app's own Sync page
//! (src/sync.rs); this one only says so.

use super::*;

pub fn sync(_g: &mut Gallery, _w: &mut Window, _cx: &mut Context<Gallery>) -> Div {
    div().child(crate::settings::tr(
        "同步页面在这一版中停用。",
        "Sync pages are off in this build.",
    ))
}
