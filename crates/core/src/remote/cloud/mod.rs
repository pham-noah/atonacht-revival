//! The cloud object's shapes, vendored without the service: the fork deleted
//! hosted cloud sync (m1), but the content-addressed object format
//! (`object`) and its API types (`api`) are the version-history store's
//! vocabulary (`crate::objects`), so they stay as data types only.

pub mod api;
pub mod conflict;
pub mod local;
pub mod object;
pub mod status;
pub use object::Kind;
