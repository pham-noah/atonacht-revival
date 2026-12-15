//! The Sync page of the components gallery, stubbed inert with the cloud
//! runtime (see `crate::cloud`): hosted sync is not part of this build.

use super::*;

pub fn sync(_g: &mut Gallery, _w: &mut Window, _cx: &mut Context<Gallery>) -> Div {
    div().child(crate::settings::tr(
        "同步页面在这一版中停用。",
        "Sync pages are off in this build.",
    ))
}
