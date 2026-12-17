//! One saved version of a file: its commit and blob in the local history
//! (`crate::objects`), newest first where a list is built.

use crate::remote::Sha;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersion {
    pub commit: Sha,
    /// None: removed in this commit.
    pub sha: Option<Sha>,
    pub size: u64,
    pub time: u64,
    pub device_name: String,
}
