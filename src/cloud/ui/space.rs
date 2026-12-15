//! Cloud storage page vocabulary, stubbed inert.
#![allow(dead_code)]

pub const PAGE: u32 = 100;

/// A question 云端空间 asks before doing something: stubbed inert (see `crate::cloud`).
#[derive(Clone, Debug)]
pub enum Ask {
    Clear { lib: String, name: String },
    ClearFile { lib: String, path: String },
    Purge { lib: String, name: String },
    Remove { lib: String, name: String },
    Separate { key: String, name: String },
}

impl Ask {
    pub fn text(&self) -> (String, String, String, bool) {
        (String::new(), String::new(), String::new(), false)
    }
}
