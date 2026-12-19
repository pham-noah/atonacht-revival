//! Every task in a vault, without re-reading the vault on every keystroke.
//!
//! Parsing one note is cheap; parsing four thousand of them on each frame is
//! not, and the Tasks screen needs them all. So this keeps what
//! [`crate::tasks::parse_tasks`] returned per file, keyed by the file's stamp —
//! the same shape of cache the store already keeps for its own listing.
//!
//! Nothing here is truth. Delete it and the tasks are still in the files; the
//! index only ever saves work, and a stale entry is a bug that a save, a
//! rescan or the next external edit clears.

use crate::tasks::{Task, parse_tasks};
use crate::vfs;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Folders that hold machinery, not notes.
const SKIP: [&str; 7] = [
    ".atonacht",
    ".atonacht",
    ".trash",
    ".stfolder",
    ".obsidian",
    ".assets",
    ".git",
];
/// The extensions atonacht reads as Markdown.
const MARKDOWN: [&str; 3] = ["md", "markdown", "mdown"];

/// A file's stamp: last change in whole seconds, and its length. A write that
/// keeps both (same second, same size) is the one case this cannot see, which is
/// why every write through the store also calls [`TaskIndex::forget`].
type Stamp = Option<(u64, u64)>;

struct Cached {
    stamp: Stamp,
    tasks: Vec<Task>,
}

/// What one file's tasks were, and when that was true.
#[derive(Default)]
pub struct TaskIndex {
    root: PathBuf,
    notes: HashMap<PathBuf, Cached>,
}

impl TaskIndex {
    /// An index over `root` — the vault folder whose contents are the notes.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            notes: HashMap::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every task in the vault, file order within each note, notes in path
    /// order. Only files whose stamp moved are read again.
    pub fn scan(&mut self) -> Vec<Task> {
        let mut files = Vec::new();
        self.walk(&self.root.clone(), &mut files);
        files.sort();
        let mut out = Vec::new();
        for path in files {
            out.extend(self.tasks_of(&path));
        }
        out
    }

    /// The tasks of one note, read from disk unless the stamp says nothing moved.
    pub fn tasks_of(&mut self, path: &Path) -> Vec<Task> {
        let stamp = self.stamp(path);
        if let Some(c) = self.notes.get(path)
            && c.stamp == stamp
        {
            return c.tasks.clone();
        }
        match vfs::read_to_string(path) {
            Ok(text) => {
                let tasks = parse_tasks(&self.rel(path), &text);
                self.notes.insert(
                    path.to_path_buf(),
                    Cached {
                        stamp,
                        tasks: tasks.clone(),
                    },
                );
                tasks
            }
            // Unreadable is not "no tasks", but it is not worth remembering either:
            // it clears as soon as the file returns.
            Err(_) => Vec::new(),
        }
    }

    /// The tasks of a note the editor already has open: the buffer wins over the
    /// file, so an edit that has not been saved yet still counts.
    pub fn note(&mut self, path: &Path, text: &str) -> Vec<Task> {
        let tasks = parse_tasks(&self.rel(path), text);
        let stamp = self.stamp(path);
        self.notes.insert(
            path.to_path_buf(),
            Cached {
                stamp,
                tasks: tasks.clone(),
            },
        );
        tasks
    }

    /// A file this app just wrote. The stamp may not have moved yet — whole
    /// seconds, and a same-length edit — so the entry goes and the next read
    /// comes from disk.
    pub fn forget(&mut self, path: &Path) {
        self.notes.remove(path);
    }

    /// Everything changed at once: a folder renamed, a sync landed, a vault opened.
    pub fn forget_all(&mut self) {
        self.notes.clear();
    }

    /// How many notes are held: what a test, or a status line, wants to know.
    pub fn held(&self) -> usize {
        self.notes.len()
    }

    fn stamp(&self, path: &Path) -> Stamp {
        let len = vfs::metadata(path).ok()?.len();
        let modified = vfs::file_times(path)?.1;
        Some((modified, len))
    }

    /// A note's path as a task carries it: relative to the vault, `/`-separated,
    /// so the same task has the same id on every machine that syncs the vault.
    fn rel(&self, path: &Path) -> String {
        let tail = path.strip_prefix(&self.root).unwrap_or(path);
        tail.components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/")
    }

    fn walk(&self, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = vfs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && SKIP.contains(&name.as_str()) {
                continue;
            }
            let kind = entry.file_type().ok();
            if kind.is_some_and(|k| k.is_dir()) {
                self.walk(&path, out);
            } else if kind.is_some_and(|k| k.is_file()) {
                let ext = name
                    .rsplit_once('.')
                    .map(|(_, e)| e.to_lowercase())
                    .unwrap_or_default();
                if MARKDOWN.contains(&ext.as_str()) {
                    out.push(path);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TaskIndex;
    use crate::vfs;
    use std::path::{Path, PathBuf};

    fn vault(name: &str) -> PathBuf {
        let dir = vfs::temp_dir()
            .join("task-index-tests")
            .join(format!("{name}-{}", vfs::process_id()));
        let _ = vfs::remove_dir_all(&dir);
        vfs::create_dir_all(dir.join("Daily notes")).unwrap();
        vfs::create_dir_all(dir.join(".atonacht/local")).unwrap();
        vfs::create_dir_all(dir.join(".trash")).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        vfs::write(path, text).unwrap();
    }

    #[test]
    fn a_vault_yields_its_tasks_and_its_machinery_yields_none() {
        let root = vault("scan");
        write(
            &root.join("Daily notes/2026-11-06.md"),
            "- [ ] a @due(2026-11-06)\n- [x] b\n",
        );
        write(&root.join("Plan.md"), "- [ ] c\n");
        write(&root.join(".atonacht/local/notes.md"), "- [ ] not a task\n");
        write(&root.join(".trash/old.md"), "- [ ] not a task either\n");
        write(&root.join("picture.png"), "not markdown");
        write(&root.join("notes.txt"), "- [ ] not markdown\n");
        let mut index = TaskIndex::new(&root);
        let tasks: Vec<String> = index.scan().into_iter().map(|t| t.id()).collect();
        assert_eq!(
            tasks,
            [
                "Daily notes/2026-11-06.md:0",
                "Daily notes/2026-11-06.md:1",
                "Plan.md:0"
            ]
        );
        assert_eq!(index.held(), 2);
    }

    #[test]
    fn a_note_edited_outside_the_app_is_read_again() {
        let root = vault("stale");
        let note = root.join("Plan.md");
        write(&note, "- [ ] first\n");
        let mut index = TaskIndex::new(&root);
        assert_eq!(index.scan().len(), 1);
        // The stamp is what tells the index to look again — a same-size rewrite
        // within the same second would not, which is why the store also forgets.
        write(&note, "- [ ] first\n- [ ] second\n");
        let tasks = index.scan();
        assert_eq!(
            tasks.len(),
            2,
            "{:?}",
            tasks.iter().map(|t| t.title.clone()).collect::<Vec<_>>()
        );
        assert_eq!(tasks[1].title, "second");
    }

    #[test]
    fn an_open_buffer_wins_over_the_file() {
        let root = vault("buffer");
        let note = root.join("Plan.md");
        write(&note, "- [ ] saved\n");
        let mut index = TaskIndex::new(&root);
        assert_eq!(
            index.note(&note, "- [ ] typed but unsaved\n")[0].title,
            "typed but unsaved"
        );
        // The cache now describes the buffer, not the file: the file is behind it.
        assert_eq!(index.tasks_of(&note)[0].title, "typed but unsaved");
        // A write through the app says so, and the file is read again.
        index.forget(&note);
        assert_eq!(index.tasks_of(&note)[0].title, "saved");
    }

    #[test]
    fn forgetting_empties_the_index() {
        let root = vault("forget");
        write(&root.join("Plan.md"), "- [ ] a\n");
        let mut index = TaskIndex::new(&root);
        index.scan();
        assert_eq!(index.held(), 1);
        index.forget_all();
        assert_eq!(index.held(), 0);
        assert_eq!(index.scan().len(), 1, "and a scan is a read from disk");
    }

    #[test]
    fn ids_are_relative_so_a_synced_vault_has_one_set_of_them() {
        let root = vault("ids");
        write(&root.join("Daily notes/2026-11-06.md"), "- [ ] a\n");
        let mut index = TaskIndex::new(&root);
        let tasks = index.scan();
        assert_eq!(tasks[0].path, "Daily notes/2026-11-06.md");
        assert_eq!(tasks[0].id(), "Daily notes/2026-11-06.md:0");
        assert!(
            !tasks[0].id().contains('\\'),
            "a task id is the same on every platform"
        );
    }
}
