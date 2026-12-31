//! The task layer: tasks are plain Markdown checkbox lines, and every operation
//! here is a line-surgical edit of the file's own text.
//!
//! The file is the truth — no index, no sidecar, nothing to rebuild — so this
//! module never holds a document model: it takes the note's text and gives back
//! the note's text, changed on one line. That is what keeps a checked task a
//! one-byte diff in Syncthing instead of a rewrite.
//!
//! The syntax is Atonacht's, kept exactly:
//!
//! ```text
//! - [ ] Water the plants @due(2026-11-06) @at(18:00) @repeat(weekly) @status(doing) !high @done(2026-11-05) #home [[Garden]]
//! ```
//!
//! `@due`, `@at`, `@done`, `@status`, `@repeat`, `!high|med|low`, `#tag`,
//! `[[link]]`; indented and `*`/`+` bullets too; `- [>]` is a dropped task and
//! is not a task at all; fenced code is not scanned.

use crate::dates::{Date, next_occurrence};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    High,
    Med,
    Low,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Med => "med",
            Priority::Low => "low",
        }
    }
}

/// One task line. `line` is the 0-based index of the line in the file, and
/// `text` is everything after the checkbox — attributes included, because that
/// is what a rewrite has to preserve.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Task {
    pub path: String,
    pub line: usize,
    pub done: bool,
    pub text: String,
    /// `text` without its attributes: what the task is about.
    pub title: String,
    /// `@due(...)` as written, not re-formatted: a line nobody edits keeps its
    /// exact bytes.
    pub due: Option<String>,
    /// `@at(18:00)`, zero padded: when the reminder goes off.
    pub at: Option<String>,
    pub priority: Option<Priority>,
    pub repeat: Option<String>,
    pub done_on: Option<String>,
    /// Board column, e.g. `doing`; none means "to do".
    pub status: Option<String>,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    /// How far the line is indented (a tab counts as 4 spaces). A task indented
    /// deeper than the one above it is one of its subtasks.
    pub depth: u16,
    /// The line of the nearest enclosing task, when this is a subtask. Set by
    /// [`parse_tasks`] (which sees the whole file); [`parse_task_line`] leaves it
    /// `None`.
    pub parent: Option<usize>,
}

impl Task {
    /// `path:line` — stable while the line stays put, which is why the board and
    /// the reminder log key on it.
    pub fn id(&self) -> String {
        format!("{}:{}", self.path, self.line)
    }

    pub fn due_date(&self) -> Option<Date> {
        self.due.as_deref().and_then(Date::parse)
    }

    pub fn done_on_date(&self) -> Option<Date> {
        self.done_on.as_deref().and_then(Date::parse)
    }
}

/// The patterns, built once. Each one is the syntax itself, so a bad pattern is
/// a bug in this file, not a runtime condition.
macro_rules! pattern {
    ($f:ident, $re:expr) => {
        fn $f() -> &'static Regex {
            static R: OnceLock<Regex> = OnceLock::new();
            R.get_or_init(|| Regex::new($re).expect("the task syntax is a fixed pattern"))
        }
    };
}

pattern!(task_re, r"^(\s*)([-*+]) \[([ xX])\] ?(.*)$");
pattern!(due_re, r"@due\((\d{4}-\d{2}-\d{2})\)");
pattern!(at_re, r"@at\((\d{1,2}:\d{2})\)");
pattern!(done_re, r"@done\((\d{4}-\d{2}-\d{2})\)");
pattern!(status_re, r"@status\(([^)]+)\)");
pattern!(repeat_re, r"@repeat\(([^)]+)\)");
pattern!(prio_re, r"(^|\s)!(high|med|low)\b");
pattern!(tag_re, r"(?:^|\s)#([\p{L}\p{N}_-]+)");
pattern!(link_re, r"\[\[([^\]]+)\]\]");
pattern!(heading_re, r"^#{1,6}\s");
pattern!(fence_re, r"^\s*```");
pattern!(dropped_re, r"\[>\]");
pattern!(spaces_re, r"\s{2,}");
pattern!(mark_re, r"\[[ xX>-]\]");

/// Which line ending the file uses: the one it already has, so a save never
/// converts a whole note.
fn eol_of(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// `content.split(/\r?\n/)` — a trailing newline leaves a final empty line, so
/// joining puts it back.
fn split_lines(content: &str) -> Vec<String> {
    content
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect()
}

/// `@due`, `@at`, `@repeat`, `@done`, `@status` and `!prio` out of the text,
/// with the whitespace they leave collapsed: the task's title.
fn title_of(text: &str) -> String {
    let mut t = due_re().replace_all(text, "").to_string();
    for one in [at_re(), repeat_re(), done_re(), status_re()] {
        t = one.replace_all(&t, "").to_string();
    }
    let t = prio_re().replace_all(&t, "$1");
    spaces_re().replace_all(&t, " ").trim().to_string()
}

fn priority_of(text: &str) -> Option<Priority> {
    prio_re().captures(text).map(|c| match &c[2] {
        "high" => Priority::High,
        "med" => Priority::Med,
        _ => Priority::Low,
    })
}

/// One line as a task, if it is one.
pub fn parse_task_line(path: &str, line: usize, raw: &str) -> Option<Task> {
    let m = task_re().captures(raw)?;
    let text = m.get(4).map_or("", |x| x.as_str()).to_string();
    let depth = indent_width(&m[1]);
    let first = |re: &Regex| {
        re.captures(&text)
            .and_then(|c| c.get(1))
            .map(|x| x.as_str().to_string())
    };
    Some(Task {
        path: path.to_string(),
        line,
        done: &m[3] != " ",
        title: title_of(&text),
        due: first(due_re()),
        at: first(at_re()).map(|t| if t.len() == 4 { format!("0{t}") } else { t }),
        priority: priority_of(&text),
        repeat: first(repeat_re()),
        done_on: first(done_re()),
        status: first(status_re()),
        tags: tag_re()
            .captures_iter(&text)
            .filter_map(|c| c.get(1))
            .map(|x| x.as_str().to_string())
            .collect(),
        links: link_re()
            .captures_iter(&text)
            .filter_map(|c| c.get(1))
            .map(|x| x.as_str().to_string())
            .collect(),
        text,
        depth,
        parent: None,
    })
}

/// Visual width of a line's leading whitespace (a tab is 4 columns).
fn indent_width(s: &str) -> u16 {
    s.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Every task in a note, in file order. Fenced code and `- [>]` are skipped, so
/// a task in an example is not a task.
pub fn parse_tasks(path: &str, content: &str) -> Vec<Task> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut stack: Vec<(u16, usize)> = Vec::new();
    for (i, raw) in split_lines(content).into_iter().enumerate() {
        if fence_re().is_match(&raw) {
            fenced = !fenced;
        }
        if fenced || dropped_re().is_match(&raw) {
            continue;
        }
        if let Some(mut t) = parse_task_line(path, i, &raw) {
            while stack.last().is_some_and(|&(d, _)| d >= t.depth) {
                stack.pop();
            }
            t.parent = stack.last().map(|&(_, line)| line);
            stack.push((t.depth, t.line));
            out.push(t);
            continue;
        }
        // A heading or a line back at the left margin ends the list; blank
        // lines and indented continuation text (a loose list) do not.
        if raw.trim().is_empty() {
            continue;
        }
        if heading_re().is_match(&raw) || indent_width(&raw) == 0 {
            stack.clear();
        }
    }
    out
}

/// The direct subtasks of the task on `line`, in file order.
pub fn children(tasks: &[Task], line: usize) -> Vec<&Task> {
    tasks.iter().filter(|t| t.parent == Some(line)).collect()
}

/// Every task under the task on `line` (its children and theirs), in file order.
/// Stops at the next task at the root's depth or shallower, so the next round of
/// a repeating task is not part of the round before it.
pub fn subtree(tasks: &[Task], line: usize) -> Vec<&Task> {
    let Some(root) = tasks.iter().find(|t| t.line == line) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in tasks.iter().filter(|t| t.line > root.line) {
        if t.depth <= root.depth {
            break;
        }
        out.push(t);
    }
    out
}

/// `(done, total)` over the subtasks of the task on `line`; `(0, 0)` when it has
/// none.
pub fn progress(tasks: &[Task], line: usize) -> (usize, usize) {
    let subs = subtree(tasks, line);
    (subs.iter().filter(|t| t.done).count(), subs.len())
}

/// Where a repeating task counts its next due date from: the old due date (the
/// default, so a missed week does not shift the series), or the day it was
/// actually completed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RepeatFrom {
    #[default]
    Due,
    Completion,
}

/// `l` checked with `@done(done_on)` — no change when it already is.
fn checked_line(l: &str, done_on: Option<&str>) -> String {
    let Some(m) = task_re().captures(l) else {
        return l.to_string();
    };
    if &m[3] != " " {
        return l.to_string();
    }
    let stamp = done_on.map(|d| format!(" @done({d})")).unwrap_or_default();
    format!("{}{} [x] {}{}", &m[1], &m[2], &m[4], stamp)
}

/// `l` unchecked with any `@done(…)` removed — no change when already unchecked.
fn unchecked_line(l: &str) -> String {
    let Some(m) = task_re().captures(l) else {
        return l.to_string();
    };
    if &m[3] == " " {
        return l.to_string();
    }
    let stripped = done_re().replace(&m[4], "").to_string();
    let collapsed = spaces_re().replace_all(&stripped, " ").to_string();
    format!("{}{} [ ] {}", &m[1], &m[2], collapsed.trim_end())
}

/// A fresh unchecked copy of a task line for a repeating round: `@done` gone,
/// everything else (indent, bullet, attributes, subtasks' own tokens) kept.
fn fresh_line(l: &str) -> String {
    let Some(m) = task_re().captures(l) else {
        return l.to_string();
    };
    let stripped = done_re().replace(&m[4], "").to_string();
    let collapsed = spaces_re().replace_all(&stripped, " ").to_string();
    format!("{}{} [ ] {}", &m[1], &m[2], collapsed.trim_end())
}

/// The line after the last line belonging to the task on `line`: its subtasks
/// (any depth) and indented continuation text under it. The next round of a
/// repeating task goes here, below the block it replaces.
fn block_end(lines: &[String], line: usize) -> usize {
    let Some(depth) = lines
        .get(line)
        .and_then(|l| task_re().captures(l))
        .map(|m| indent_width(&m[1]))
    else {
        return line + 1;
    };
    let mut end = line + 1;
    for (i, l) in lines.iter().enumerate().skip(line + 1) {
        if l.trim().is_empty() {
            continue;
        }
        if heading_re().is_match(l) {
            break;
        }
        match task_re().captures(l) {
            Some(m) if indent_width(&m[1]) <= depth => break,
            Some(_) => end = i + 1,
            None if indent_width(l) <= depth => break,
            None => end = i + 1,
        }
    }
    end
}

fn parsed(lines: &[String]) -> Vec<Task> {
    parse_tasks("", &lines.join("\n"))
}

fn direct_children(tasks: &[Task], line: usize) -> Vec<usize> {
    tasks
        .iter()
        .filter(|t| t.parent == Some(line))
        .map(|t| t.line)
        .collect()
}

fn desc_lines(tasks: &[Task], line: usize) -> Vec<usize> {
    subtree(tasks, line).iter().map(|t| t.line).collect()
}

/// The enclosing task lines of `line`, nearest first.
fn ancestors(tasks: &[Task], line: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut cur = line;
    while let Some(p) = tasks.iter().find(|t| t.line == cur).and_then(|t| t.parent) {
        out.push(p);
        cur = p;
    }
    out
}

/// Check `line` (and its open subtasks) and, when it repeats, start the next
/// round below its block: a fresh parent with fresh copies of its subtasks.
/// The line is assumed still unchecked.
fn complete(lines: &mut Vec<String>, line: usize, done_on: Option<&str>, repeat_from: RepeatFrom) {
    let tasks = parsed(lines);
    let Some(task) = tasks.iter().find(|t| t.line == line).cloned() else {
        return;
    };
    let desc = desc_lines(&tasks, line);
    for &d in &desc {
        lines[d] = checked_line(&lines[d], done_on);
    }
    lines[line] = checked_line(&lines[line], done_on);
    let (Some(rule), Some(due)) = (task.repeat.clone(), task.due.clone()) else {
        return;
    };
    let from = match (repeat_from, done_on) {
        (RepeatFrom::Completion, Some(d)) => d.to_string(),
        _ => due,
    };
    let Some(next) = next_occurrence(&from, &rule) else {
        return;
    };
    let parent = fresh_line(&lines[line]);
    let parent = due_re()
        .replace(&parent, format!("@due({next})").as_str())
        .to_string();
    let mut block = vec![parent];
    for &d in &desc {
        block.push(fresh_line(&lines[d]));
    }
    let at = block_end(lines, line);
    lines.splice(at..at, block);
}

/// Check or uncheck one task, and keep its subtasks consistent with it.
///
/// Checking a task ticks its open subtasks too; checking the last open subtask
/// ticks its parent, all the way up. Unchecking a task unchecks its subtasks,
/// and unchecking a subtask unchecks the tasks above it. A repeating task gets
/// its next round inserted below its whole block — when it has subtasks, the
/// new round is a fresh parent with fresh copies of them — and the round that
/// was ticked stays where it is, done.
pub fn toggle(
    content: &str,
    line: usize,
    done_on: Option<&str>,
    repeat_from: RepeatFrom,
) -> String {
    let tasks = parse_tasks("", content);
    let Some(target) = tasks.iter().find(|t| t.line == line) else {
        return content.to_string();
    };
    let mut lines = split_lines(content);
    let desc = desc_lines(&tasks, line);
    let anc = ancestors(&tasks, line);
    if target.done {
        lines[line] = unchecked_line(&lines[line]);
        for &d in &desc {
            lines[d] = unchecked_line(&lines[d]);
        }
        for &a in &anc {
            lines[a] = unchecked_line(&lines[a]);
        }
        return lines.join(eol_of(content));
    }
    complete(&mut lines, line, done_on, repeat_from);
    if target.parent.is_some() {
        // A parent completes when its last child does, and that in turn can
        // complete the parent's parent. Repeat rounds land below the block, so
        // the ancestor lines above it never shift.
        loop {
            let ts = parsed(&lines);
            let mut progressed = false;
            for &a in &anc {
                let Some(parent) = ts.iter().find(|t| t.line == a) else {
                    continue;
                };
                if parent.done {
                    continue;
                }
                let kids = direct_children(&ts, a);
                if kids.is_empty() {
                    continue;
                }
                let all_done = kids
                    .iter()
                    .all(|&k| ts.iter().find(|t| t.line == k).is_some_and(|t| t.done));
                if all_done {
                    complete(&mut lines, a, done_on, repeat_from);
                    progressed = true;
                    break;
                }
            }
            if !progressed {
                break;
            }
        }
    }
    lines.join(eol_of(content))
}

/// Add an indented subtask to the task on `line`, after its last existing
/// subtask (or right under it when it has none): `  - [ ] text`, one level
/// deeper than the parent.
pub fn add_subtask(content: &str, line: usize, text: &str) -> String {
    let mut lines = split_lines(content);
    let Some(m) = lines
        .get(line)
        .and_then(|l| task_re().captures(l))
        .map(|m| m[1].to_string())
    else {
        return content.to_string();
    };
    let entry = format!("{m}  - [ ] {}", text.trim());
    let at = block_end(&lines, line);
    lines.insert(at, entry);
    lines.join(eol_of(content))
}

/// Set the checkbox character — `-` for a dropped task, which stays in the note
/// but leaves every list.
pub fn set_mark(content: &str, line: usize, mark: &str) -> String {
    let mut lines = split_lines(content);
    if let Some(l) = lines.get_mut(line) {
        *l = mark_re()
            .replace(l, format!("[{mark}]").as_str())
            .to_string();
    }
    lines.join(eol_of(content))
}

/// Drop one task's line, leaving everything else exactly as it was.
pub fn remove(content: &str, line: usize) -> String {
    let mut lines = split_lines(content);
    if line < lines.len() {
        lines.remove(line);
    }
    lines.join(eol_of(content))
}

/// What to change about a task. `None` keeps the value the line already has;
/// `Some(None)` removes the attribute; `Some(Some(v))` sets it.
#[derive(Clone, Default, Debug)]
pub struct TaskEdit {
    pub title: Option<String>,
    pub due: Option<Option<String>>,
    pub at: Option<Option<String>>,
    pub repeat: Option<Option<String>>,
    pub status: Option<Option<String>>,
    pub priority: Option<Option<Priority>>,
}

/// Rewrite one task line in the canonical attribute order — title, `@due`,
/// `@at`, `@repeat`, `@status`, `!prio`, `@done` — keeping tags and links in the
/// text.
pub fn edit(content: &str, line: usize, edit: &TaskEdit) -> String {
    let mut lines = split_lines(content);
    let Some(m) = lines.get(line).and_then(|l| task_re().captures(l)) else {
        return content.to_string();
    };
    let (indent, bullet, mark) = (m[1].to_string(), m[2].to_string(), m[3].to_string());
    let Some(old) = parse_task_line("", line, &lines[line]) else {
        return content.to_string();
    };
    let pick = |f: &Option<Option<String>>, had: &Option<String>| match f {
        None => had.clone(),
        Some(v) => v.clone(),
    };
    let title = edit
        .title
        .clone()
        .unwrap_or_else(|| old.title.clone())
        .trim()
        .to_string();
    let due = pick(&edit.due, &old.due);
    let at = pick(&edit.at, &old.at);
    let repeat = pick(&edit.repeat, &old.repeat);
    let status = pick(&edit.status, &old.status);
    let priority = match edit.priority {
        None => old.priority,
        Some(p) => p,
    };
    let mut parts = vec![title];
    if let Some(d) = &due {
        parts.push(format!("@due({d})"));
        if let Some(a) = &at {
            parts.push(format!("@at({a})"));
        }
    }
    if let Some(r) = &repeat {
        parts.push(format!("@repeat({r})"));
    }
    if let Some(s) = &status {
        parts.push(format!("@status({s})"));
    }
    if let Some(p) = priority {
        parts.push(format!("!{}", p.as_str()));
    }
    if let Some(d) = &old.done_on {
        parts.push(format!("@done({d})"));
    }
    lines[line] = format!("{indent}{bullet} [{mark}] {}", parts.join(" "));
    lines.join(eol_of(content))
}

/// Add a task at the end of the `Plan` section, or make that section when the
/// note has none.
pub fn add(content: &str, text: &str, section: &str) -> String {
    let mut lines = split_lines(content);
    let entry = format!("- [ ] {}", text.trim());
    let head = Regex::new(&format!(r"(?i)^#{{1,6}}\s+{}\s*$", regex::escape(section)))
        .expect("an escaped heading is a pattern");
    match lines.iter().position(|l| head.is_match(l)) {
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            lines.extend([
                "".to_string(),
                format!("## {section}"),
                entry,
                String::new(),
            ]);
        }
        Some(h) => {
            let mut end = h + 1;
            while end < lines.len() && !heading_re().is_match(&lines[end]) {
                end += 1;
            }
            let mut at = end;
            while at > h + 1 && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.insert(at, entry);
        }
    }
    lines.join(eol_of(content))
}

/// Open tasks by when they are due, for the Tasks screen.
#[derive(Clone, Debug, Default)]
pub struct Groups {
    pub overdue: Vec<Task>,
    pub today: Vec<Task>,
    pub week: Vec<Task>,
    pub later: Vec<Task>,
    pub no_date: Vec<Task>,
}

impl Groups {
    pub fn open(&self) -> usize {
        self.overdue.len()
            + self.today.len()
            + self.week.len()
            + self.later.len()
            + self.no_date.len()
    }
}

/// Open tasks in five buckets, each in due order. `today` is passed in because
/// the caller owns the clock. An empty box (`- [ ] `) is a prompt to type after,
/// not a task, so it lands in no bucket.
pub fn group(tasks: &[Task], today: Date) -> Groups {
    let week_end = today.add_days(6);
    // Only the top-level tasks fill the five buckets; a subtask lives with its
    // parent, not beside it.
    let mut open: Vec<&Task> = tasks
        .iter()
        .filter(|t| !t.done && t.parent.is_none() && !t.title.trim().is_empty())
        .collect();
    // Undated tasks sort after every dated one, the way an empty `@due` would.
    open.sort_by_key(|t| t.due.clone().unwrap_or_else(|| "9".to_string()));
    let mut g = Groups::default();
    for t in open {
        match t.due_date() {
            None => g.no_date.push(t.clone()),
            Some(d) if d < today => g.overdue.push(t.clone()),
            Some(d) if d == today => g.today.push(t.clone()),
            Some(d) if d <= week_end => g.week.push(t.clone()),
            Some(_) => g.later.push(t.clone()),
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::{
        Priority, RepeatFrom, TaskEdit, add, add_subtask, children, edit, group, parse_task_line,
        parse_tasks, progress, remove, set_mark, subtree, toggle,
    };
    use crate::dates::Date;

    const NOTE: &str = "# Plan\n\n- [ ] Water the plants @due(2026-11-06) @repeat(weekly) !high #home [[Garden]]\n- [x] Pay rent @done(2026-11-01)\n\n## Later\n\n- [ ] Read the brief\n";

    #[test]
    fn an_empty_checkbox_is_a_prompt_not_a_task() {
        let tasks = parse_tasks("a.md", "## Plan\n\n- [ ] \n- [ ] Real\n");
        let g = group(&tasks, Date::new(2026, 12, 9));
        assert_eq!(g.open(), 1);
        assert_eq!(g.no_date[0].title, "Real");
    }

    #[test]
    fn a_line_is_a_task_and_its_attributes_come_out_of_the_title() {
        let t = parse_task_line(
            "a.md",
            0,
            "- [ ] Water the plants @due(2026-11-06) @repeat(weekly) !high #home [[Garden]]",
        )
        .unwrap();
        assert_eq!(
            t.title, "Water the plants #home [[Garden]]",
            "tags and links stay in the title"
        );
        assert_eq!(t.due.as_deref(), Some("2026-11-06"));
        assert_eq!(t.repeat.as_deref(), Some("weekly"));
        assert_eq!(t.priority, Some(Priority::High));
        assert_eq!(t.tags, ["home"]);
        assert_eq!(t.links, ["Garden"]);
        assert!(!t.done);
        assert_eq!(t.id(), "a.md:0");
        assert_eq!(
            t.text,
            "Water the plants @due(2026-11-06) @repeat(weekly) !high #home [[Garden]]"
        );
        // Indented and `*`/`+` bullets are tasks too, and a box may be empty.
        assert!(parse_task_line("a.md", 3, "    * [X] Nested").unwrap().done);
        assert_eq!(parse_task_line("a.md", 3, "+ [ ] ").unwrap().title, "");
        // Not tasks: a quote block, a bullet with no checkbox, a box with no bullet.
        assert!(parse_task_line("a.md", 0, "> [ ] Not a task").is_none());
        assert!(parse_task_line("a.md", 0, "- no checkbox").is_none());
        assert!(parse_task_line("a.md", 0, "  [ ] no bullet").is_none());
    }

    #[test]
    fn the_attributes_read_the_way_atonacht_writes_them() {
        let t = parse_task_line(
            "a.md",
            0,
            "- [ ] Call @due(2026-11-06) @at(9:05) @status(in review) @repeat(monthly:29) @done(2026-11-05) !med",
        )
        .unwrap();
        assert_eq!(
            t.at.as_deref(),
            Some("09:05"),
            "a reminder time is zero padded"
        );
        assert_eq!(
            t.status.as_deref(),
            Some("in review"),
            "a column name may hold a space"
        );
        assert_eq!(t.repeat.as_deref(), Some("monthly:29"));
        assert_eq!(t.done_on.as_deref(), Some("2026-11-05"));
        assert_eq!(t.priority, Some(Priority::Med));
        assert_eq!(t.title, "Call");
        assert_eq!(t.done_on_date(), Some(Date::new(2026, 11, 5)));
        assert_eq!(t.due_date(), Some(Date::new(2026, 11, 6)));
    }

    #[test]
    fn tags_and_links_are_taken_from_the_text() {
        let t = parse_task_line(
            "a.md",
            0,
            "- [ ] Ship #prune and #release-2 to [[Notes/Plan|called something else]]",
        )
        .unwrap();
        assert_eq!(t.tags, ["prune", "release-2"]);
        assert_eq!(t.links, ["Notes/Plan|called something else"]);
        // A `#` that starts a word is a tag; one inside a word is not.
        let t = parse_task_line("a.md", 0, "- [ ] issue#3 and #tag").unwrap();
        assert_eq!(t.tags, ["tag"], "{:?}", t.tags);
    }

    #[test]
    fn a_checkbox_keeps_the_line_ending_the_file_has() {
        // A vault edited on Windows is CRLF; Syncthing and git both see a file
        // that changed every line if the task layer rewrites the endings.
        let src = "# t\r\n\r\n- [ ] Ship it\r\n- [ ] Other\r\n";
        let out = toggle(src, 2, Some("2026-12-08"), RepeatFrom::Due);
        assert_eq!(
            out,
            "# t\r\n\r\n- [x] Ship it @done(2026-12-08)\r\n- [ ] Other\r\n"
        );
        assert_eq!(out.len(), src.len() + " @done(2026-12-08)".len());
        let undone = toggle(&out, 2, None, RepeatFrom::Due);
        assert_eq!(undone, src, "and unchecking gives the file back");
    }

    #[test]
    fn a_note_yields_its_tasks_and_code_fences_yield_none() {
        let tasks = parse_tasks("a.md", NOTE);
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].line, 2);
        assert_eq!(tasks[1].line, 3);
        assert!(tasks[1].done);
        assert_eq!(tasks[2].title, "Read the brief");
        let fenced = "```\n- [ ] Not a task\n```\n- [ ] A task\n";
        assert_eq!(parse_tasks("a.md", fenced).len(), 1);
        assert_eq!(
            parse_tasks("a.md", "- [>] dropped @due(2026-11-06)\n- [ ] kept\n").len(),
            1
        );
    }

    #[test]
    fn checking_a_task_writes_one_line_and_stamps_the_day() {
        let before = "# t\n\n- [ ] Ship it\n\n- [ ] Other\n";
        let after = toggle(before, 2, Some("2026-12-08"), RepeatFrom::Due);
        assert_eq!(
            after,
            "# t\n\n- [x] Ship it @done(2026-12-08)\n\n- [ ] Other\n"
        );
        // Without a date, no stamp — the caller may not know what day it is.
        assert_eq!(toggle("- [ ] a\n", 0, None, RepeatFrom::Due), "- [x] a\n");
        // A last line with no newline keeps that shape.
        assert_eq!(toggle("- [ ] a", 0, None, RepeatFrom::Due), "- [x] a");
        // CRLF notes stay CRLF.
        assert_eq!(
            toggle("- [ ] a\r\n- [ ] b\r\n", 0, None, RepeatFrom::Due),
            "- [x] a\r\n- [ ] b\r\n"
        );
        // Unchecking takes the stamp away and touches nothing else.
        assert_eq!(
            toggle("- [x] a @done(2026-12-01) #tag\n", 0, None, RepeatFrom::Due),
            "- [ ] a #tag\n"
        );
        // Not a task: the note comes back untouched, byte for byte.
        assert_eq!(
            toggle("# t\n", 0, Some("2026-12-08"), RepeatFrom::Due),
            "# t\n"
        );
        assert_eq!(toggle("", 7, Some("2026-12-08"), RepeatFrom::Due), "");
    }

    #[test]
    fn a_repeating_task_starts_its_next_round_below_itself() {
        let note = "- [ ] Water plants @due(2026-10-20) @repeat(weekly)\n";
        let due = toggle(note, 0, Some("2026-10-20"), RepeatFrom::Due);
        assert_eq!(
            due,
            "- [x] Water plants @due(2026-10-20) @repeat(weekly) @done(2026-10-20)\n- [ ] Water plants @due(2026-10-27) @repeat(weekly)\n"
        );
        // Counted from the day it was actually done, the series keeps the new rhythm.
        let done_late = toggle(note, 0, Some("2026-10-29"), RepeatFrom::Completion);
        assert_eq!(
            done_late.lines().nth(1).unwrap(),
            "- [ ] Water plants @due(2026-11-05) @repeat(weekly)"
        );
        // A rule nobody knows adds nothing rather than guessing a date.
        let odd = toggle(
            "- [ ] x @due(2026-10-20) @repeat(whenever)\n",
            0,
            Some("2026-10-20"),
            RepeatFrom::Due,
        );
        assert_eq!(
            odd.split('\n').count(),
            2,
            "one line, plus the empty one after its newline"
        );
        // A repeat with no due date has nothing to count from.
        let nodate = toggle(
            "- [ ] x @repeat(weekly)\n",
            0,
            Some("2026-10-20"),
            RepeatFrom::Due,
        );
        assert_eq!(nodate.split('\n').count(), 2, "{nodate:?}");
        // Indentation carries to the new line, so a nested task stays nested.
        let nested = toggle(
            "  - [ ] x @due(2026-10-20) @repeat(daily)\n",
            0,
            None,
            RepeatFrom::Due,
        );
        assert_eq!(
            nested.lines().nth(1).unwrap(),
            "  - [ ] x @due(2026-10-21) @repeat(daily)"
        );
    }

    #[test]
    fn dropping_a_task_leaves_it_in_the_note_and_out_of_the_lists() {
        let note = "- [ ] a\n- [ ] b\n";
        let dropped = set_mark(note, 0, "-");
        assert_eq!(dropped, "- [-] a\n- [ ] b\n");
        assert_eq!(
            parse_tasks("a.md", &dropped).len(),
            1,
            "a dropped task is not a task"
        );
        assert_eq!(
            set_mark("- [x] a\n", 0, " "),
            "- [ ] a\n",
            "a dropped task can be put back"
        );
        // Removing takes the line and nothing else.
        assert_eq!(remove(note, 0), "- [ ] b\n");
        assert_eq!(remove(note, 9), note);
    }

    #[test]
    fn editing_rewrites_the_line_in_canonical_order() {
        let note = "- [ ] Urgent !high @status(doing) @due(2026-10-30) #tag [[Link]]\n";
        let out = edit(
            note,
            0,
            &TaskEdit {
                due: Some(Some("2026-11-02".into())),
                ..Default::default()
            },
        );
        assert_eq!(
            out, "- [ ] Urgent #tag [[Link]] @due(2026-11-02) @status(doing) !high\n",
            "canonical order, with tags and links kept where they were"
        );
        // Clearing an attribute leaves the rest; `None` keeps it.
        let out = edit(
            note,
            0,
            &TaskEdit {
                priority: Some(None),
                status: Some(Some("in review".into())),
                ..Default::default()
            },
        );
        assert_eq!(
            out,
            "- [ ] Urgent #tag [[Link]] @due(2026-10-30) @status(in review)\n"
        );
        // A new title, and `@at` only exists on a task that has a due date.
        let out = edit(
            "- [ ] Old @due(2026-10-30)\n",
            0,
            &TaskEdit {
                title: Some("New".into()),
                at: Some(Some("18:00".into())),
                ..Default::default()
            },
        );
        assert_eq!(out, "- [ ] New @due(2026-10-30) @at(18:00)\n");
        let out = edit(
            "- [ ] Old\n",
            0,
            &TaskEdit {
                at: Some(Some("18:00".into())),
                ..Default::default()
            },
        );
        assert_eq!(out, "- [ ] Old\n", "no due date, no reminder time");
        // A done task keeps its stamp through an edit.
        let out = edit(
            "- [x] Done @done(2026-10-01)\n",
            0,
            &TaskEdit {
                due: Some(Some("2026-11-01".into())),
                ..Default::default()
            },
        );
        assert_eq!(out, "- [x] Done @due(2026-11-01) @done(2026-10-01)\n");
        // A dropped task is not a task, so nothing edits it — it has to be
        // restored before it can be changed.
        let out = edit(
            "- [-] Dropped\n",
            0,
            &TaskEdit {
                title: Some("Still dropped".into()),
                ..Default::default()
            },
        );
        assert_eq!(out, "- [-] Dropped\n");
        // Not a task line: untouched.
        assert_eq!(
            edit(
                "# h\n",
                0,
                &TaskEdit {
                    title: Some("x".into()),
                    ..Default::default()
                }
            ),
            "# h\n"
        );
    }

    #[test]
    fn a_new_task_lands_at_the_end_of_the_plan_section() {
        let note = "# Today\n\nsomething\n\n## Plan\n\n- [ ] one\n\n## Notes\n\ntext\n";
        let out = add(note, "two", "Plan");
        assert_eq!(
            out,
            "# Today\n\nsomething\n\n## Plan\n\n- [ ] one\n- [ ] two\n\n## Notes\n\ntext\n"
        );
        // A note with no Plan section gets one at the end, with no doubled blank lines.
        let out = add("# Today\n\ntext\n\n\n", "first", "Plan");
        assert_eq!(out, "# Today\n\ntext\n\n## Plan\n- [ ] first\n");
        // A section heading matches whatever its level and spacing.
        let out = add("### plan\n\n- [x] old\n", "new", "Plan");
        assert_eq!(out, "### plan\n\n- [x] old\n- [ ] new\n");
        // Nothing to add to: the file is one line.
        assert_eq!(add("", "x", "Plan"), "\n## Plan\n- [ ] x\n");
    }

    #[test]
    fn open_tasks_bucket_by_when_they_are_due() {
        let note = "- [ ] overdue @due(2026-11-01)\n- [ ] today @due(2026-11-06)\n- [ ] soon @due(2026-11-09)\n- [ ] later @due(2026-12-01)\n- [ ] none\n- [x] done @due(2026-11-01)\n";
        let g = group(&parse_tasks("a.md", note), Date::new(2026, 11, 6));
        assert_eq!(g.overdue.len(), 1);
        assert_eq!(g.today.len(), 1);
        assert_eq!(
            g.week.len(),
            1,
            "the week is today and the following six days"
        );
        assert_eq!(g.later.len(), 1);
        assert_eq!(g.no_date.len(), 1);
        assert_eq!(g.open(), 5, "done tasks are not listed");
        // Due order inside a bucket; the seventh day out is still this week.
        let many =
            "- [ ] b @due(2026-11-04)\n- [ ] a @due(2026-11-02)\n- [ ] last @due(2026-11-07)\n";
        let g = group(&parse_tasks("a.md", many), Date::new(2026, 11, 1));
        assert_eq!(
            g.week.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
            ["a", "b", "last"]
        );
        // Undated tasks come last, in file order.
        let g = group(
            &parse_tasks("a.md", "- [ ] y\n- [ ] x\n"),
            Date::new(2026, 11, 6),
        );
        assert_eq!(
            g.no_date
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>(),
            ["y", "x"]
        );
    }

    #[test]
    fn a_toggle_touches_exactly_one_line_of_a_real_note() {
        // The contract this module exists for: byte-level write fidelity.
        let before = NOTE;
        let after = toggle(before, 2, Some("2026-12-08"), RepeatFrom::Due);
        let (b, a): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
        assert_eq!(a.len(), b.len() + 1, "a repeat adds one line");
        assert_eq!(a[0..2], b[0..2]);
        assert_eq!(
            a[2],
            "- [x] Water the plants @due(2026-11-06) @repeat(weekly) !high #home [[Garden]] @done(2026-12-08)"
        );
        assert_eq!(
            a[3],
            "- [ ] Water the plants @due(2026-11-13) @repeat(weekly) !high #home [[Garden]]"
        );
        assert_eq!(a[4..], b[3..], "everything after the task is untouched");
        // Without a repeat only the one line changes: one character of checkbox,
        // and the stamp.
        let after = toggle(before, 7, Some("2026-12-08"), RepeatFrom::Due);
        let split = before.rfind("- [ ] Read the brief").unwrap();
        assert!(after.starts_with(&before[..split]));
        assert_eq!(&after[split..], "- [x] Read the brief @done(2026-12-08)\n");
        assert_eq!(
            after.len(),
            before.len() + " @done(2026-12-08)".len(),
            "the checkbox keeps its width; only the stamp is new"
        );
    }

    const TREE: &str = "- [ ] Ship 1.0 @due(2027-01-10) @repeat(weekly)\n  - [ ] Write notes\n  - [ ] Tag it\n    - [ ] Sign it\n- [ ] Other\n";

    #[test]
    fn indentation_makes_a_tree() {
        let ts = parse_tasks("a.md", TREE);
        assert_eq!(ts.len(), 5);
        assert_eq!(ts[0].parent, None);
        assert_eq!(ts[1].parent, Some(0));
        assert_eq!(ts[2].parent, Some(0));
        assert_eq!(ts[3].parent, Some(2), "deeper under its own parent");
        assert_eq!(ts[4].parent, None, "back at the left margin");
        assert_eq!(children(&ts, 0).len(), 2);
        assert_eq!(subtree(&ts, 0).len(), 3);
        assert_eq!(progress(&ts, 0), (0, 3));
        // A heading or a left-margin line ends the tree.
        let loose = "- [ ] A\n\n  - [ ] B\n\npara\n  - [ ] C\n# Next\n  - [ ] D\n";
        let ts = parse_tasks("a.md", loose);
        assert_eq!(ts[1].parent, Some(0), "blank line keeps a loose list");
        assert_eq!(ts[2].parent, None, "a left-margin line ends the list");
        assert_eq!(ts[3].parent, None, "a heading ends the list");
    }

    #[test]
    fn buckets_hold_only_top_level_tasks() {
        let ts = parse_tasks("a.md", TREE);
        let g = group(&ts, Date::new(2027, 1, 1));
        assert_eq!(
            g.open(),
            2,
            "the parent and the other task, not its subtasks"
        );
    }

    #[test]
    fn ticking_a_parent_ticks_its_subtasks() {
        let after = toggle(TREE, 0, Some("2026-12-31"), RepeatFrom::Due);
        let lines: Vec<&str> = after.lines().collect();
        assert!(lines[0].starts_with("- [x] Ship 1.0") && lines[0].ends_with("@done(2026-12-31)"));
        assert!(lines[1].starts_with("  - [x] Write notes"));
        assert!(lines[2].starts_with("  - [x] Tag it"));
        assert!(lines[3].starts_with("    - [x] Sign it"));
        // The repeating round is a fresh parent with fresh subtasks, below the done block.
        assert!(lines[4].starts_with("- [ ] Ship 1.0 @due(2027-01-17) @repeat(weekly)"));
        assert!(lines[5].starts_with("  - [ ] Write notes"));
        assert!(lines[6].starts_with("  - [ ] Tag it"));
        assert!(lines[7].starts_with("    - [ ] Sign it"));
        assert!(
            lines[8].starts_with("- [ ] Other"),
            "unrelated task untouched"
        );
    }

    #[test]
    fn the_last_subtask_completes_its_parent_and_unticking_reverses_it() {
        let once = toggle(TREE, 1, Some("2026-12-31"), RepeatFrom::Due);
        assert!(
            once.lines()
                .nth(1)
                .unwrap()
                .starts_with("  - [x] Write notes")
        );
        assert!(
            once.lines().next().unwrap().contains("[ ] Ship 1.0"),
            "one child open, parent stays open"
        );
        // Tick the other two: ticking the parent's second child also ticks its
        // own grandchild, and the parent completes and starts its next round.
        let two = toggle(&once, 2, Some("2026-12-31"), RepeatFrom::Due);
        let lines: Vec<&str> = two.lines().collect();
        assert!(
            lines[0].starts_with("- [x] Ship 1.0") && lines[0].ends_with("@done(2026-12-31)"),
            "the last subtask completes the parent: {lines:?}"
        );
        assert!(
            lines[3].starts_with("    - [x] Sign it"),
            "the grandchild ticked with its parent child"
        );
        assert!(
            lines[4].starts_with("- [ ] Ship 1.0 @due(2027-01-17)"),
            "the repeat starts its next round below the done block"
        );
        assert!(lines[5].starts_with("  - [ ] Write notes"));
        // Unticking a child takes the parent back out of done; the new round is
        // not part of the old one.
        let back = toggle(&two, 2, Some("2026-12-31"), RepeatFrom::Due);
        let b: Vec<&str> = back.lines().collect();
        assert!(b[0].starts_with("- [ ] Ship 1.0"), "parent unchecked");
        assert!(b[2].starts_with("  - [ ] Tag it"));
        assert!(
            b[4].starts_with("- [ ] Ship 1.0 @due(2027-01-17)"),
            "next round untouched"
        );
        // Unticking a done parent unchecks everything under it.
        let opened = toggle(&two, 0, None, RepeatFrom::Due);
        let o: Vec<&str> = opened.lines().collect();
        assert!(
            (0..4).all(|i| !o[i].contains("[x]")),
            "the done block is unchecked"
        );
        assert!(
            o[4].starts_with("- [ ] Ship 1.0 @due(2027-01-17)"),
            "the next round is not touched"
        );
    }

    #[test]
    fn add_subtask_lands_below_the_existing_ones() {
        let one = add_subtask(TREE, 0, "Pack box");
        let lines: Vec<&str> = one.lines().collect();
        assert_eq!(lines[4], "  - [ ] Pack box", "after Sign it, before Other");
        assert_eq!(lines[5], "- [ ] Other");
        let bare = add_subtask("- [ ] Solo\n- [ ] Next\n", 0, "Step");
        assert_eq!(bare, "- [ ] Solo\n  - [ ] Step\n- [ ] Next\n");
    }
}
