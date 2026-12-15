//! The sidebar's cloud marks, stubbed inert: no folder syncs, so there is
//! nothing to tip about.

use fdl_core::remote::cloud::status::FolderSync;
use gpui::Div;

pub const CLOUD_W: f32 = 0.;

pub fn tip(_f: FolderSync) -> Option<Div> {
    None
}
