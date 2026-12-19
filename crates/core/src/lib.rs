//! Atonacht's document engine, free of any UI: the block model, DocxXML
//! reading and writing, the editing core with undo, the library on disk,
//! and Markdown / HTML import plus Markdown export.

// std calls that panic in a browser (clippy.toml); natively web_time is std, so only here.
#![cfg_attr(target_family = "wasm", deny(clippy::disallowed_methods))]

pub mod app_dirs;
pub mod app_url;
pub mod asset_users;
pub mod block_ref;
pub mod board;
pub mod changes;
pub mod clip_html;
pub mod comments;
pub mod conflict;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod control;
pub mod daily;
pub mod data_images;
pub mod dates;
pub mod diagram;
pub mod diff;
pub mod doc_stats;
pub mod docxml;
pub mod drop_later;
pub mod editor;
pub mod emoji;
pub mod file_diff;
pub mod file_ids;
pub mod file_version;
pub mod find;
pub mod folder_dir;
#[cfg(test)]
mod format_fuzz_tests;
#[cfg(not(target_family = "wasm"))]
pub mod git_export;
#[cfg(not(target_family = "wasm"))]
pub mod git_history;
pub mod guides;
#[cfg(not(target_family = "wasm"))]
pub mod history_ops;
pub mod html_page;
pub mod lang;
pub mod markdown;
pub mod merge;
pub mod merge_file;
pub mod model;
pub mod natural;
pub mod object;
pub mod objects;
pub mod palette;
pub mod paste;
pub mod paths;
pub mod picture;
pub mod pins;
pub mod proofing;
pub mod props;
pub mod provenance;
pub mod remote;
pub mod shown;
pub mod spacing;
pub mod spell;
pub mod store;
pub mod sync_base;
pub mod table;
pub mod task_index;
pub mod task_reminders;
pub mod tasks;
pub mod template;
pub mod time;
pub mod top_folders;
pub mod versions;
pub mod vfs;
pub mod whiteboard;
pub mod writers;
#[cfg(not(target_family = "wasm"))]
pub mod zip_export;
