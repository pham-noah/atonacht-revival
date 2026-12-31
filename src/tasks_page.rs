//! Tasks: every open task in every note of the open folders, in five buckets.
//!
//! This page invents nothing about a task — `fdl_core::tasks` parses the lines and
//! `fdl_core::tasks::group` sorts them into overdue / today / this week / later /
//! no date. Ticking one goes through the store's own `toggle_task`, the same call
//! the CLI makes, so `@done(…)` is stamped and `@repeat` rolls over exactly once.

use crate::app::{View, Workspace};
use crate::design::{Button, ButtonSize};
use crate::input::{TextField, TextFieldEvent};
use crate::shared_store::SharedStore;
use crate::theme::Theme;
use crate::ui::{TipExt, TitleBarExt};
use fdl_core::dates::{DAY_NAMES, Date, MONTHS};
use fdl_core::tasks::{self, Priority, RepeatFrom, Task, TaskEdit};
use fdl_core::time::days_in_month;
use gpui::prelude::FluentBuilder;
use gpui::prelude::*;
use gpui::*;
use std::path::PathBuf;
use std::rc::Rc;

/// Which lane a card is put in: one of the five date buckets, or a category someone made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LaneId {
    Date(usize),
    Category(String),
}

/// A category name as the note token `@status(…)` can hold it: one line, no parentheses.
fn lane_name(s: &str) -> String {
    s.replace(['(', ')', '\n', '\r', '\t'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The categories someone made on the Board. They live in `<settings>/board_lanes.json` so an
/// empty category is still there for the next card; which card sits in one is in the note itself
/// (`@status(name)` on the task line), so it syncs and travels with the file.
fn lanes_path() -> PathBuf {
    crate::store::Store::settings_dir().join("board_lanes.json")
}

fn load_lanes() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read(lanes_path())
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|n| lane_name(&n))
        .filter(|n| !n.is_empty())
        .collect();
    out.dedup();
    out
}

/// Every category someone has saved on the Board (including empty ones).
pub(crate) fn saved_lanes() -> Vec<String> {
    load_lanes()
}

fn save_lanes(lanes: &[String]) {
    let root = crate::store::Store::settings_dir();
    let _ = std::fs::create_dir_all(&root);
    if let Ok(b) = serde_json::to_vec(lanes) {
        let _ = std::fs::write(lanes_path(), b);
    }
}

/// What one scan found, and what the page needs of it.
pub struct Tasks {
    tasks: Rc<Vec<Task>>,
    /// Notes read by that scan, for the caption above the list.
    notes: usize,
    scanning: bool,
    error: Option<String>,
    pub adding: Entity<TextField>,
    /// 看板: the lane whose "Add a card" composer is open (None: every lane shows its button),
    /// and the field it types into.
    board_add: Option<LaneId>,
    board_field: Entity<TextField>,
    /// 看板: the categories someone made, the composer that names a new one, and the field.
    lanes: Vec<String>,
    cat_add: bool,
    cat_field: Entity<TextField>,
    /// 子任务: the parent whose add-subtask composer is open (its note and line) and the
    /// field it types into.
    sub_add: Option<(String, usize)>,
    sub_field: Entity<TextField>,
    /// 看板: cards whose subtask checklist is unfolded.
    open_cards: std::collections::HashSet<(String, usize)>,
    /// 重复: the task whose repeat picker is open (its note and line).
    repeat_pick: Option<(String, usize)>,
    /// The note paths, in the order the folders list them, so a row's caption can
    /// say which note it came from without opening the file again.
    roots: Rc<Vec<PathBuf>>,
    /// Which month the calendar shows, and which day its list is cut to.
    month: Option<(i64, u32)>,
    day: Option<Date>,
    _subs: Vec<Subscription>,
}

impl Tasks {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let adding =
            cx.new(|cx| TextField::new(crate::settings::tr("添加任务…", "Add a task…"), cx));
        let board_field = cx.new(|cx| {
            let mut f = TextField::new(crate::settings::tr("添加卡片…", "Add a card…"), cx);
            f.placeholder_color = Theme::text_disabled();
            f
        });
        let cat_field = cx.new(|cx| {
            let mut f = TextField::new(crate::settings::tr("分类名称…", "Category name…"), cx);
            f.placeholder_color = Theme::text_disabled();
            f
        });
        let sub_field = cx.new(|cx| {
            let mut f = TextField::new(crate::settings::tr("添加子任务…", "Add a subtask…"), cx);
            f.placeholder_color = Theme::text_disabled();
            f
        });
        let focus = adding.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        // Enter in the field writes the task into today's note and clears the field;
        // Escape puts the keyboard back in the page.
        let subs = vec![
            cx.subscribe_in(&adding, window, |w, _, ev: &TextFieldEvent, _, cx| {
                if matches!(ev, TextFieldEvent::Submit)
                    && let Some(t) = w.tasks.as_mut()
                {
                    t.add(cx);
                }
            }),
            // The board's composer: Enter adds the card, Escape closes it.
            cx.subscribe_in(
                &board_field,
                window,
                |w, _, ev: &TextFieldEvent, window, cx| match ev {
                    TextFieldEvent::Submit => w.board_commit(window, cx),
                    TextFieldEvent::Cancel => w.board_cancel(cx),
                    _ => {}
                },
            ),
            // The new-category composer: Enter makes the lane, Escape closes it.
            cx.subscribe_in(
                &cat_field,
                window,
                |w, _, ev: &TextFieldEvent, _, cx| match ev {
                    TextFieldEvent::Submit => w.board_cat_commit(cx),
                    TextFieldEvent::Cancel => w.board_cat_cancel(cx),
                    _ => {}
                },
            ),
            // The add-subtask composer: Enter writes the subtask, Escape closes it.
            cx.subscribe_in(
                &sub_field,
                window,
                |w, _, ev: &TextFieldEvent, window, cx| match ev {
                    TextFieldEvent::Submit => {
                        if let Some(t) = w.tasks.as_mut() {
                            t.subtask_commit(window, cx);
                        }
                    }
                    TextFieldEvent::Cancel => {
                        if let Some(t) = w.tasks.as_mut() {
                            t.subtask_cancel(cx);
                        }
                    }
                    _ => {}
                },
            ),
        ];
        let mut this = Self {
            tasks: Rc::new(vec![]),
            notes: 0,
            scanning: false,
            error: None,
            adding,
            board_add: None,
            board_field,
            lanes: load_lanes(),
            cat_add: false,
            cat_field,
            sub_add: None,
            sub_field,
            open_cards: std::collections::HashSet::new(),
            repeat_pick: None,
            roots: Rc::new(vec![]),
            month: None,
            day: None,
            _subs: subs,
        };
        this.rescan(cx);
        this
    }

    /// Read every open folder off the main thread and show what came back.
    pub fn rescan(&mut self, cx: &mut Context<Workspace>) {
        if self.scanning {
            return;
        }
        let roots: Vec<PathBuf> = cx
            .global::<SharedStore>()
            .shown_tops()
            .into_iter()
            .map(|t| t.2)
            .collect();
        if roots.is_empty() {
            self.tasks = Rc::new(vec![]);
            self.notes = 0;
            self.error = None;
            return;
        }
        self.scanning = true;
        self.error = None;
        self.roots = Rc::new(roots.clone());
        let work = cx.background_executor().spawn(async move {
            let mut all = Vec::new();
            let mut notes = 0;
            for root in roots {
                let mut index = fdl_core::task_index::TaskIndex::new(root.clone());
                all.extend(index.scan());
                notes += index.held();
            }
            (all, notes)
        });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |w, cx| {
                let Some(t) = w.tasks.as_mut() else { return };
                t.tasks = Rc::new(done.0);
                t.notes = done.1;
                t.scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Tick a task: one line of one note, through the store.
    fn tick(&mut self, task: &Task, cx: &mut Context<Workspace>) {
        let path = task.path.clone();
        let line = task.line;
        let today = Date::today().to_string();
        self.error = crate::tasks_page::write(cx, &path, move |store, id| {
            store
                .toggle_task(id, line, Some(&today), RepeatFrom::Due)
                .map(|_| ())
        })
        .err()
        .map(|e| format!("{e}"));
        self.rescan(cx);
        cx.notify();
    }

    /// Add a line to today's note, under `## Plan` (or at the end when the note
    /// has no such heading). A note that does not exist yet is made from the
    /// vault's template, through the store, like any other.
    fn add(&mut self, cx: &mut Context<Workspace>) {
        let text = self.adding.read(cx).text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.adding.update(cx, |f, cx| f.set_text("", cx));
        self.write_new_task(&text, None, None, cx);
    }

    /// One new task in today's note, under `## Plan` (or at the end when the note has no such
    /// heading): the text, plus `@due` when a board lane asked for a date and `@status` when a
    /// category lane asked for one. A note that does not exist yet is made from the vault's
    /// template, through the store, like any other.
    fn write_new_task(
        &mut self,
        text: &str,
        due: Option<&str>,
        status: Option<&str>,
        cx: &mut Context<Workspace>,
    ) {
        let mut line = text.to_string();
        if let Some(d) = due {
            line.push_str(&format!(" @due({d})"));
        }
        if let Some(s) = status {
            line.push_str(&format!(" @status({s})"));
        }
        let today = Date::today();
        let dir = fdl_core::daily::DEFAULT_DIR;
        let rel = fdl_core::daily::path(dir, today);
        let result = crate::tasks_page::write_to_note(cx, &rel, move |content| {
            let content = if content.is_empty() {
                fdl_core::daily::new_note(today, None)
            } else {
                content.to_string()
            };
            tasks::add(&content, &line, "Plan")
        });
        if let Err(e) = result {
            self.error = Some(format!("{e}"));
        }
        self.rescan(cx);
        cx.notify();
    }

    /// Add a card from a lane's composer: a date lane rides on the line as `@due`, a category
    /// lane as `@status(name)` — the same tokens a card dropped on that lane takes.
    fn add_card(&mut self, lane: &LaneId, text: &str, cx: &mut Context<Workspace>) {
        match lane {
            LaneId::Date(column) => {
                let due = column_due(*column, Date::today());
                self.write_new_task(text, due.as_deref(), None, cx);
            }
            LaneId::Category(name) => self.write_new_task(text, None, Some(name), cx),
        }
    }

    /// Open the add-subtask composer under a parent task and put the keyboard in it.
    fn subtask_open(
        &mut self,
        path: String,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        self.sub_add = Some((path, line));
        self.sub_field.update(cx, |f, cx| f.set_text("", cx));
        let focus = self.sub_field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn subtask_cancel(&mut self, cx: &mut Context<Workspace>) {
        self.sub_add = None;
        self.sub_field.update(cx, |f, cx| f.set_text("", cx));
        cx.notify();
    }

    /// Enter or 添加 in the add-subtask composer: one indented line lands after the
    /// parent's existing subtasks, and the composer stays open for the next one.
    fn subtask_commit(&mut self, window: &mut Window, cx: &mut Context<Workspace>) {
        let Some((path, line)) = self.sub_add.clone() else {
            return;
        };
        let text = self.sub_field.read(cx).text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.sub_field.update(cx, |f, cx| f.set_text("", cx));
        let result = crate::tasks_page::write(cx, &path, move |store, id| {
            store.add_subtask(id, line, &text).map(|_| ())
        });
        if let Err(e) = result {
            self.error = Some(format!("{e}"));
        }
        self.rescan(cx);
        let focus = self.sub_field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Fold or unfold a board card's subtask checklist.
    fn toggle_card_subs(&mut self, key: (String, usize), cx: &mut Context<Workspace>) {
        if !self.open_cards.remove(&key) {
            self.open_cards.insert(key);
        }
        cx.notify();
    }

    /// Open or close the repeat picker under a task.
    fn toggle_repeat_pick(&mut self, path: String, line: usize, cx: &mut Context<Workspace>) {
        let key = (path, line);
        if self.repeat_pick.as_ref() == Some(&key) {
            self.repeat_pick = None;
        } else {
            self.repeat_pick = Some(key);
        }
        cx.notify();
    }

    /// Give a task a repeat rule (`None` clears it) through the store's edit path.
    fn set_repeat(
        &mut self,
        path: &str,
        line: usize,
        rule: Option<&'static str>,
        cx: &mut Context<Workspace>,
    ) {
        let edit = TaskEdit {
            title: None,
            due: None,
            at: None,
            repeat: Some(rule.map(str::to_string)),
            status: None,
            priority: None,
        };
        let result = write(cx, path, move |store, id| {
            store.edit_task(id, line, &edit).map(|_| ())
        });
        if let Err(e) = result {
            self.error = Some(format!("{e}"));
        }
        self.repeat_pick = None;
        self.rescan(cx);
    }
}

/// `f` on the store that owns `path`, with that file open: the write every task
/// change goes through. `Open, edit, save` — never a bare file write.
pub(crate) fn write(
    cx: &mut App,
    path: &str,
    f: impl FnOnce(&mut fdl_core::store::Store, &str) -> anyhow::Result<()> + 'static,
) -> anyhow::Result<()> {
    let mut f = Some(f);
    let mut out: Option<anyhow::Result<()>> = None;
    // A task's path is vault-relative (`Projects/plan.md`), so it is joined to
    // each open folder in turn: whichever store holds the file is the one that
    // writes it, and a file outside the folders is an error, not a silent write.
    let roots: Vec<PathBuf> = cx
        .global::<SharedStore>()
        .shown_tops()
        .into_iter()
        .map(|t| t.2)
        .collect();
    for root in roots {
        if out.is_some() {
            break;
        }
        let abs = root.join(path);
        let store = cx.global::<SharedStore>();
        store.each(|s| {
            if out.is_some() {
                return;
            }
            if let Ok(id) = s.open_local(&abs)
                && let Some(f) = f.take()
            {
                out = Some(f(s, &id));
            }
        });
    }
    out.unwrap_or_else(|| Err(anyhow::anyhow!("{path} is not in an open folder")))
}

/// Write `rel` (relative to the first open folder) through the store: a note that is
/// there is saved as `f(read)`; one that is not is created at its own path as `f("")`,
/// so a day's note exists as a document from its first byte instead of a save into
/// nothing. Both paths are the store's own (`save_markdown_text`, `create_markdown_at`),
/// never a bare file write.
pub(crate) fn write_to_note(
    cx: &mut App,
    rel: &str,
    f: impl FnOnce(&str) -> String + 'static,
) -> anyhow::Result<()> {
    let roots = cx.global::<SharedStore>().shown_tops();
    let Some((_, _, root, _)) = roots.first().cloned() else {
        return Err(anyhow::anyhow!("no folder open"));
    };
    let path = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let mut f = Some(f);
    let mut out: Option<anyhow::Result<()>> = None;
    let store = cx.global::<SharedStore>();
    store.each(|s| {
        if out.is_some() {
            return;
        }
        let existing = s.open_local(&path).ok();
        let Some(g) = f.take() else { return };
        out = Some(match existing {
            Some(id) => match std::fs::read_to_string(&path) {
                Ok(read) => s.save_markdown_text(&id, &g(&read)).map(|_| ()),
                Err(e) => Err(e.into()),
            },
            None => s.create_markdown_at(rel, &g("")).map(|_| ()),
        });
    });
    out.unwrap_or_else(|| Err(anyhow::anyhow!("could not open {rel}")))
}

impl Workspace {
    pub(crate) fn render_tasks(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.tasks.is_none() {
            self.tasks = Some(Tasks::new(window, cx));
        }
        let Some(t) = self.tasks.as_mut() else {
            return div().into_any_element();
        };
        let today = Date::today();
        let all: Vec<Task> = t.tasks.iter().cloned().collect();
        let groups = tasks::group(&t.tasks, today);
        let sub_add = t.sub_add.clone();
        let sub_field = t.sub_field.clone();
        let repeat_pick = t.repeat_pick.clone();

        let mut page = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(Theme::bg_body())
            .text_color(Theme::text());

        page = page.child(tasks_header(groups.open(), View::Tasks, None, cx));

        let mut list = div().id("tasks-list").flex_1().min_h_0().flex().flex_col();

        // Add a task: the field sits where the new task will land, not in the title bar.
        list = list.child(
            div()
                .id("tasks-add-row")
                .no_drag()
                .flex_none()
                .mx(px(16.))
                .mt(px(10.))
                .h(px(32.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .border_1()
                .border_color(Theme::line_border())
                .child(
                    div()
                        .flex_none()
                        .text_size(px(14.))
                        .text_color(Theme::text_caption())
                        .child("+"),
                )
                .child(div().flex_1().min_w_0().child(t.adding.clone())),
        );

        if let Some(e) = t.error.clone() {
            list = list.child(
                div()
                    .px(px(16.))
                    .py(px(8.))
                    .text_size(px(12.))
                    .text_color(Theme::text_caption())
                    .child(e),
            );
        }

        let mut any = false;
        let mut rows = 0usize;
        for (title, tasks) in [
            (crate::settings::tr("逾期", "Overdue"), &groups.overdue),
            (crate::settings::tr("今天", "Today"), &groups.today),
            (crate::settings::tr("本周", "This week"), &groups.week),
            (crate::settings::tr("以后", "Later"), &groups.later),
            (crate::settings::tr("无日期", "No date"), &groups.no_date),
        ] {
            if tasks.is_empty() {
                continue;
            }
            any = true;
            let notes = tasks
                .iter()
                .map(|x| x.path.as_str())
                .collect::<std::collections::HashSet<_>>()
                .len();
            list = list.child(
                div()
                    .flex_none()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Theme::text_caption())
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(Theme::text_caption())
                            .opacity(0.7)
                            .child(format!("{}", tasks.len())),
                    )
                    .child(
                        div()
                            .ml_auto()
                            .text_size(px(10.))
                            .text_color(Theme::text_caption())
                            .child(if notes == 1 {
                                crate::localized_format!("来自 {} 篇笔记", "from {} note", notes)
                            } else {
                                crate::localized_format!("来自 {} 篇笔记", "from {} notes", notes)
                            }),
                    ),
            );
            for task in tasks {
                let ix = rows;
                rows += 1;
                let prog = tasks::progress(&all, task.line);
                let progress = (prog.1 > 0).then_some(prog);
                list = list.child(task_list_row(cx, task, ix, 0, progress, true));
                // The repeat picker hangs under the row it belongs to.
                if repeat_pick.as_ref() == Some(&(task.path.clone(), task.line)) {
                    list = list.child(div().flex_none().pl(px(38.)).pr(px(16.)).pb(px(8.)).child(
                        repeat_picker(cx, task.repeat.as_deref(), &task.path, task.line),
                    ));
                }
                // The add-subtask composer sits right under its parent, above the children.
                if sub_add.as_ref() == Some(&(task.path.clone(), task.line)) {
                    list = list.child(subtask_composer(cx, &sub_field, 0));
                }
                for sub in tasks::subtree(&all, task.line) {
                    let ix = rows;
                    rows += 1;
                    let level = (sub.depth.saturating_sub(task.depth) as usize).max(1);
                    let prog = tasks::progress(&all, sub.line);
                    let progress = (prog.1 > 0).then_some(prog);
                    list = list.child(task_list_row(cx, sub, ix, level, progress, false));
                    if sub_add.as_ref() == Some(&(sub.path.clone(), sub.line)) {
                        list = list.child(subtask_composer(cx, &sub_field, level));
                    }
                }
            }
        }

        if !any {
            list = list.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(Theme::text_caption())
                    .child(if t.scanning {
                        crate::settings::tr("正在读取…", "Reading…")
                    } else {
                        crate::settings::tr("没有未完成的任务", "No open tasks")
                    }),
            );
        }

        page.child(list).into_any_element()
    }
}

/// Which note a task came from, as `Daily notes/2026-12-08`.
/// A date as the row shows it: `8 Dec` (or `12월 8일` in Korean), not the file's `2026-12-08`.
fn short_date(due: &str) -> String {
    match Date::parse(due) {
        Some(d) => match crate::settings::lang() {
            crate::settings::Lang::Ko => format!("{}월 {}일", d.m, d.d),
            crate::settings::Lang::En => {
                d.short_long().split(", ").nth(1).unwrap_or(due).to_string()
            }
            crate::settings::Lang::Ar => format!("{} {}", d.d, month_name_ar(d.m)),
            crate::settings::Lang::Ru => format!("{} {}", d.d, month_name_ru(d.m)),
            _ => {
                let i = (d.m.clamp(1, 12) - 1) as usize;
                format!("{} {}", d.d, crate::settings::tr(MONTHS_ZH[i], MONTHS[i]))
            }
        },
        None => due.to_string(),
    }
}

fn month_name_ar(m: u32) -> &'static str {
    [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ][(m.clamp(1, 12) - 1) as usize]
}

/// The genitive a month takes after a day (`8 декабря`); the table has the nominative, for headers.
fn month_name_ru(m: u32) -> &'static str {
    [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ][(m.clamp(1, 12) - 1) as usize]
}

/// 日历 and 看板, over the same scan as the list: one dataset, three ways to see
/// it. Both are made of the same parts — hairline rows, atonacht captions, the
/// window's own colours — so they read as pages of this app, not widgets.
impl Workspace {
    /// A card dropped on a lane: a date lane gives the task that lane's date — overdue is
    /// yesterday, today is today, this week tomorrow, later a week out, and "no date" takes
    /// `@due` away — and takes it out of whatever category it was in; a category lane sets
    /// `@status(name)` and leaves the date alone. A task already in that lane stays where it
    /// is. Everything else on the line is written back as it was, through the store, like a
    /// tick.
    fn reschedule(
        &mut self,
        path: &str,
        line: usize,
        due: Option<&str>,
        status: Option<&str>,
        lane: LaneId,
        cx: &mut Context<Self>,
    ) {
        let today = Date::today();
        let edit = match &lane {
            LaneId::Date(column) => {
                let in_column = column_date(*column, due.and_then(Date::parse), today);
                if in_column.is_none() && status.is_none() {
                    return;
                }
                match in_column {
                    Some(wanted) => tasks::TaskEdit {
                        due: Some(wanted),
                        status: Some(None),
                        ..Default::default()
                    },
                    None => tasks::TaskEdit {
                        status: Some(None),
                        ..Default::default()
                    },
                }
            }
            LaneId::Category(name) => {
                if status == Some(name.as_str()) {
                    return;
                }
                tasks::TaskEdit {
                    status: Some(Some(name.clone())),
                    ..Default::default()
                }
            }
        };
        let path = path.to_string();
        let outcome = crate::tasks_page::write(cx, &path, move |store, id| {
            store.edit_task(id, line, &edit).map(|_| ())
        })
        .err()
        .map(|e| format!("{e}"));
        if let Some(t) = self.tasks.as_mut() {
            t.error = outcome;
            t.rescan(cx);
        }
    }

    /// The page's state, made the first time a task view is shown.
    fn task_state(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<&mut Tasks> {
        if self.tasks.is_none() {
            self.tasks = Some(Tasks::new(window, cx));
        }
        self.tasks.as_mut()
    }

    /// 日历: the month, a count on every day that has work, and the day's tasks
    /// under it. The same tasks as the list, in time instead of in buckets.
    pub(crate) fn render_calendar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = Date::today();
        let Some(t) = self.task_state(window, cx) else {
            return div().into_any_element();
        };
        let (y, m) = t.month.unwrap_or((today.y, today.m));
        let day = t.day.unwrap_or(today);
        let repeat_pick = t.repeat_pick.clone();

        // What falls on each day of this month, counted once; subtasks live under
        // their parent, not on the calendar.
        let mut counts: std::collections::HashMap<Date, usize> = std::collections::HashMap::new();
        for task in t.tasks.iter() {
            if task.parent.is_none()
                && let Some(d) = task.due_date()
                && d.y == y
                && d.m == m
            {
                *counts.entry(d).or_default() += 1;
            }
        }
        let of_day: Vec<Task> = t
            .tasks
            .iter()
            .filter(|x| x.parent.is_none() && x.due_date() == Some(day))
            .cloned()
            .collect();

        let month_name = crate::settings::tr(MONTHS_ZH[m as usize - 1], MONTHS[m as usize - 1]);
        let mut grid = div()
            .flex_none()
            .flex()
            .flex_col()
            .border_b(px(1.))
            .border_color(Theme::line_divider());

        // Mon … Sun, the week the grid is cut into.
        let mut head = div()
            .flex_none()
            .h(px(24.))
            .flex()
            .items_center()
            .border_b(px(1.))
            .border_color(Theme::line_divider());
        const DAY_NAMES_KO: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];
        const DAY_NAMES_AR: [&str; 7] = ["إثن", "ثلا", "أرب", "خمي", "جمع", "سبت", "أحد"];
        const DAY_NAMES_ES: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
        const DAY_NAMES_FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
        const DAY_NAMES_JA: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];
        const DAY_NAMES_TR: [&str; 7] = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
        const DAY_NAMES_VI: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
        const DAY_NAMES_ZT: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
        const DAY_NAMES_RU: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
        for (i, d) in DAY_NAMES.iter().enumerate() {
            head = head.child(
                div()
                    .flex_1()
                    .pl(px(8.))
                    .text_size(px(10.))
                    .text_color(Theme::text_caption())
                    .child(match crate::settings::lang() {
                        crate::settings::Lang::Ko => DAY_NAMES_KO[i],
                        crate::settings::Lang::En => &d[..3],
                        crate::settings::Lang::Ar => DAY_NAMES_AR[i],
                        crate::settings::Lang::Es => DAY_NAMES_ES[i],
                        crate::settings::Lang::Fr => DAY_NAMES_FR[i],
                        crate::settings::Lang::Ja => DAY_NAMES_JA[i],
                        crate::settings::Lang::Tr => DAY_NAMES_TR[i],
                        crate::settings::Lang::Vi => DAY_NAMES_VI[i],
                        crate::settings::Lang::ZhTw => DAY_NAMES_ZT[i],
                        crate::settings::Lang::Ru => DAY_NAMES_RU[i],
                    }),
            );
        }
        grid = grid.child(head);

        let first = Date::new(y, m, 1);
        let lead = first.weekday() as i64;
        let len = days_in_month(y, m) as i64;
        let cells = ((lead + len + 6) / 7) * 7;
        let mut row: Vec<AnyElement> = Vec::new();
        for i in 0..cells {
            let n = i - lead + 1;
            let mut cell = div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .h(px(74.))
                .p(px(6.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .border_t(px(1.))
                .border_l(px(1.))
                .border_color(Theme::line_divider());
            if n < 1 || n > len {
                // The grey days either side of the month keep the grid square.
                cell = cell.bg(Theme::bg_overlay());
                row.push(cell.into_any_element());
                if row.len() == 7 {
                    grid = grid.child(div().flex_none().flex().children(row));
                    row = Vec::new();
                }
                continue;
            }
            let date = Date::new(y, m, n as u32);
            let here = date == day;
            let is_today = date == today;
            if here {
                cell = cell
                    .bg(Theme::primary_fill_1())
                    .border_1()
                    .border_color(Theme::primary());
            }
            let mut top = div().flex().items_center().gap(px(4.));
            top = top.child(
                div()
                    .text_size(px(11.))
                    .font_weight(if is_today {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(format!("{n}")),
            );
            if is_today {
                // Today: a small accent dot beside the number, so the day is found without reading.
                top = top.child(
                    div()
                        .flex_none()
                        .size(px(5.))
                        .rounded(px(3.))
                        .bg(Theme::primary()),
                );
            }
            let mut cell = cell.child(top);
            if let Some(c) = counts.get(&date) {
                let label = crate::localized_format!("{} 项", "{} due", c);
                cell = cell.child(
                    div()
                        .text_size(px(10.))
                        .text_color(Theme::text_caption())
                        .truncate()
                        .child(label),
                );
            }
            let cell = cell
                .id(("cal-day", i as usize))
                .cursor_pointer()
                .hover(|s| s.bg(Theme::bg_overlay()))
                .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
                    if let Some(t) = w.tasks.as_mut() {
                        t.day = Some(date);
                    }
                    cx.notify();
                }));
            row.push(cell.into_any_element());
            if row.len() == 7 {
                grid = grid.child(div().flex_none().flex().children(row));
                row = Vec::new();
            }
        }
        if !row.is_empty() {
            grid = grid.child(div().flex_none().flex().children(row));
        }

        let mut page = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(Theme::bg_body())
            .text_color(Theme::text());
        // The month stepper sits left of the view switch, which stays where it is in every view.
        let open = tasks::group(&t.tasks, today).open();
        let month_label = match crate::settings::lang() {
            crate::settings::Lang::Ko => format!("{y}년 {m}월"),
            _ => format!("{month_name} {y}"),
        };
        let controls = div()
            .no_drag()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_w_0()
            .child(
                div()
                    .mr(px(4.))
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(Theme::text_caption())
                    .child(month_label),
            )
            .child(step_button(cx, "‹", -1))
            .child(step_button(cx, "›", 1))
            .child(today_button(cx))
            .into_any_element();
        page = page.child(tasks_header(open, View::Calendar, Some(controls), cx));
        page = page.child(div().flex_none().px(px(16.)).pt(px(12.)).child(grid));
        // The day's tasks: the date and its rows in one card, so the list belongs to the day instead of
        // floating under the grid as more page text.
        let n_day = of_day.len();
        let mut day_list = div().flex().flex_col();
        if of_day.is_empty() {
            day_list = day_list.child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .text_size(px(12.))
                    .text_color(Theme::text_caption())
                    .child(crate::settings::tr(
                        "这一天没有任务",
                        "Nothing due this day",
                    )),
            );
        }
        for task in of_day {
            let prog = tasks::progress(&t.tasks, task.line);
            let progress = (prog.1 > 0).then_some(prog);
            day_list = day_list.child(task_row(
                cx,
                &task,
                short_date(&task.due.clone().unwrap_or_default()),
                progress,
            ));
            if repeat_pick.as_ref() == Some(&(task.path.clone(), task.line)) {
                day_list =
                    day_list.child(div().flex_none().pl(px(36.)).pr(px(16.)).pb(px(8.)).child(
                        repeat_picker(cx, task.repeat.as_deref(), &task.path, task.line),
                    ));
            }
        }
        page = page.child(
            div()
                .flex_none()
                .mx(px(16.))
                .mt(px(6.))
                .mb(px(16.))
                .flex()
                .flex_col()
                .rounded(px(9.))
                .border_1()
                .border_color(Theme::line_border())
                .bg(Theme::bg_overlay())
                .child(
                    div()
                        .h(px(34.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(match crate::settings::lang() {
                                    crate::settings::Lang::Ko => {
                                        format!("{}년 {}월 {}일", day.y, day.m, day.d)
                                    }
                                    crate::settings::Lang::En => day.long(),
                                    crate::settings::Lang::Ar => {
                                        format!("{} {} {}", day.d, month_name_ar(day.m), day.y)
                                    }
                                    crate::settings::Lang::Ru => {
                                        format!("{} {} {}", day.d, month_name_ru(day.m), day.y)
                                    }
                                    _ => format!("{} {} {}", day.d, month_name, day.y),
                                }),
                        )
                        .when(n_day > 0, |d| {
                            d.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(Theme::text_caption())
                                    .child(crate::localized_format!("{} 项", "{} due", n_day)),
                            )
                        }),
                )
                .child(day_list),
        );
        page.into_any_element()
    }

    /// 看板: the five buckets as Trello-style lanes — full-height columns that scroll on their
    /// own, a count in each header, cards that tick on click and move between lanes on a drop,
    /// and an "Add a card" composer at the foot of every lane.
    pub(crate) fn render_board(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = Date::today();
        let Some(t) = self.task_state(window, cx) else {
            return div().into_any_element();
        };
        let all: Vec<Task> = t.tasks.iter().cloned().collect();
        let board_add = t.board_add.clone();
        let cat_add = t.cat_add;
        let board_field = t.board_field.clone();
        let cat_field = t.cat_field.clone();
        let open_cards = t.open_cards.clone();
        let repeat_pick = t.repeat_pick.clone();
        let mut cats = t.lanes.clone();

        // Cards without a category fill the five date lanes; `@status(name)` puts a card in its
        // own category lane instead, whatever its date. A saved category shows while empty.
        // Subtasks are not cards: they live on their parent's card.
        let category_of = |task: &Task| {
            task.status
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let plain: Vec<Task> = all
            .iter()
            .filter(|x| {
                x.parent.is_none()
                    && !x.done
                    && !x.title.trim().is_empty()
                    && category_of(x).is_none()
            })
            .cloned()
            .collect();
        let open = all
            .iter()
            .filter(|x| x.parent.is_none() && !x.done && !x.title.trim().is_empty())
            .count();
        let groups = tasks::group(&plain, today);
        for x in all.iter() {
            if x.parent.is_some() {
                continue;
            }
            if let Some(name) = category_of(x)
                && !cats.contains(&name)
            {
                cats.push(name);
            }
        }
        let date_lanes: [(&'static str, &Vec<Task>); 5] = [
            (crate::settings::tr("逾期", "Overdue"), &groups.overdue),
            (crate::settings::tr("今天", "Today"), &groups.today),
            (crate::settings::tr("本周", "This week"), &groups.week),
            (crate::settings::tr("以后", "Later"), &groups.later),
            (crate::settings::tr("无日期", "No date"), &groups.no_date),
        ];
        let mut lanes: Vec<(LaneId, String, Vec<Task>)> = date_lanes
            .into_iter()
            .enumerate()
            .map(|(column, (name, bucket))| {
                (LaneId::Date(column), name.to_string(), bucket.clone())
            })
            .collect();
        for name in cats {
            let cards: Vec<Task> = all
                .iter()
                .filter(|x| {
                    x.parent.is_none()
                        && !x.done
                        && !x.title.trim().is_empty()
                        && category_of(x).as_deref() == Some(name.as_str())
                })
                .cloned()
                .collect();
            lanes.push((LaneId::Category(name.clone()), name, cards));
        }

        // The row must be at least as wide as its lanes' minimums, or the sideways scroller
        // sees no overflow and cannot reach a lane past the window's right edge.
        let tail_w = if cat_add { 220. } else { 38. };
        let min_row = px(32. + lanes.len() as f32 * 168. + tail_w + lanes.len() as f32 * 12.);
        let mut lanes_row = div()
            .flex()
            .w_full()
            .min_w(min_row)
            .items_start()
            .gap(px(12.))
            .px(px(16.))
            .py(px(12.));
        let mut ix = 0usize;
        for (i, (id, name, bucket)) in lanes.into_iter().enumerate() {
            // A lane takes a drop: the card's `@due` or `@status` moves to this lane, through
            // the same store write as a tick. Lanes share the width so five fit the window; a
            // narrow window keeps each at 168 px and scrolls sideways. Each lane is only as tall
            // as its cards: the page scrolls down when they run past the window.
            let deleting = match &id {
                LaneId::Category(n) => Some(n.clone()),
                LaneId::Date(_) => None,
            };
            let dot = match &id {
                LaneId::Date(0) => Theme::danger(),
                LaneId::Date(1) => Theme::primary(),
                LaneId::Date(2) => crate::design::color::warning(),
                LaneId::Date(3) => Theme::text_caption(),
                LaneId::Date(_) => Theme::line_sheet(),
                LaneId::Category(_) => [
                    Theme::primary(),
                    crate::design::color::warning(),
                    Theme::danger(),
                    Theme::primary_500(),
                ][i % 4],
            };
            let drop_lane = id.clone();
            let mut col = div()
                .id(("board-col", i))
                .flex_1()
                .min_w(px(168.))
                .max_w(px(360.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(8.))
                .rounded(px(12.))
                .border_1()
                .border_color(Theme::line_border())
                .bg(Theme::bg_overlay())
                .drag_over::<DraggedTask>(|s, _, _, _| s.border_color(Theme::primary()))
                .on_drop(cx.listener(move |w, d: &DraggedTask, _, cx| {
                    w.reschedule(
                        &d.path,
                        d.line,
                        d.due.as_deref(),
                        d.status.as_deref(),
                        drop_lane.clone(),
                        cx,
                    )
                }))
                .child(lane_head(
                    &name,
                    dot,
                    bucket.len(),
                    deleting.map(|n| delete_cat_button(cx, n)),
                ));
            let mut cards = div()
                .id(("board-col-cards", i))
                .flex()
                .flex_col()
                .gap(px(8.))
                .pb(px(2.));
            for task in &bucket {
                let subs: Vec<Task> = tasks::subtree(&all, task.line)
                    .into_iter()
                    .cloned()
                    .collect();
                let expanded = open_cards.contains(&(task.path.clone(), task.line));
                let pick = repeat_pick.as_ref() == Some(&(task.path.clone(), task.line));
                cards = cards.child(board_card(cx, task, ix, id.clone(), &subs, expanded, pick));
                ix += 1;
            }
            if bucket.is_empty() {
                cards = cards.child(drop_pad());
            }
            col = col.child(cards);
            col = if board_add.as_ref() == Some(&id) {
                col.child(board_composer(cx, &board_field))
            } else {
                col.child(board_add_button(cx, i, id.clone()))
            };
            lanes_row = lanes_row.child(col);
        }
        lanes_row = lanes_row.child(if cat_add {
            board_category_composer(cx, &cat_field)
        } else {
            board_add_category_button(cx)
        });
        // The lanes keep their own height; sideways scrolls when the window is narrower than
        // the row, and the whole board scrolls down when the cards run past the window.
        let board = div()
            .id("board-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .id("board-scroll-x")
                    .overflow_x_scroll()
                    .child(lanes_row),
            );

        let mut page = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(Theme::bg_body())
            .text_color(Theme::text());
        page = page.child(tasks_header(open, View::Board, None, cx));
        page.child(board).into_any_element()
    }

    /// Open a lane's composer and put the keyboard in it.
    fn board_open_add(&mut self, lane: LaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.tasks.as_mut() {
            t.board_add = Some(lane);
            t.cat_add = false;
            t.board_field.update(cx, |f, cx| f.set_text("", cx));
            let focus = t.board_field.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn board_cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(t) = self.tasks.as_mut() {
            t.board_add = None;
            t.board_field.update(cx, |f, cx| f.set_text("", cx));
        }
        cx.notify();
    }

    /// Enter or 添加 in a lane's composer: the text becomes a card in today's note, dated or
    /// categorised for the lane, and the composer stays open for the next one.
    fn board_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.tasks.as_mut() else {
            return;
        };
        let Some(lane) = t.board_add.clone() else {
            return;
        };
        let text = t.board_field.read(cx).text.trim().to_string();
        if text.is_empty() {
            return;
        }
        t.board_field.update(cx, |f, cx| f.set_text("", cx));
        t.add_card(&lane, &text, cx);
        if let Some(t) = self.tasks.as_mut() {
            let focus = t.board_field.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        }
    }

    /// Open the new-category composer at the end of the lanes.
    fn board_open_cat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.tasks.as_mut() {
            t.cat_add = true;
            t.board_add = None;
            t.cat_field.update(cx, |f, cx| f.set_text("", cx));
            let focus = t.cat_field.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn board_cat_cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(t) = self.tasks.as_mut() {
            t.cat_add = false;
            t.cat_field.update(cx, |f, cx| f.set_text("", cx));
        }
        cx.notify();
    }

    /// Enter or 添加 in the new-category composer: the name becomes a lane, saved so an empty
    /// category is still there for the next card.
    fn board_cat_commit(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.tasks.as_mut() else {
            return;
        };
        let name = lane_name(&t.cat_field.read(cx).text);
        if name.is_empty() {
            return;
        }
        t.cat_field.update(cx, |f, cx| f.set_text("", cx));
        if !t.lanes.contains(&name) {
            t.lanes.push(name);
            save_lanes(&t.lanes);
        }
        t.cat_add = false;
        cx.notify();
    }

    /// The × on a category lane: the category is forgotten and its cards go back to their date
    /// lanes. The tasks themselves stay in their notes.
    fn board_delete_cat(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(t) = self.tasks.as_mut() else {
            return;
        };
        let category_of = |task: &Task| {
            task.status
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let cards: Vec<(String, usize)> = t
            .tasks
            .iter()
            .filter(|x| category_of(x).as_deref() == Some(name.as_str()))
            .map(|x| (x.path.clone(), x.line))
            .collect();
        t.lanes.retain(|n| n != &name);
        save_lanes(&t.lanes);
        let edit = tasks::TaskEdit {
            status: Some(None),
            ..Default::default()
        };
        let mut error = None;
        for (path, line) in cards {
            let edit = edit.clone();
            if let Err(e) = crate::tasks_page::write(cx, &path, move |store, id| {
                store.edit_task(id, line, &edit).map(|_| ())
            }) {
                error = Some(format!("{e}"));
            }
        }
        if let Some(t) = self.tasks.as_mut() {
            if error.is_some() {
                t.error = error;
            }
            t.rescan(cx);
        }
        cx.notify();
    }
}

/// The Tasks header, drawn the same in every view: name, how much is open, and the
/// List · Calendar · Board switch in the right corner. `controls` sits left of the switch, for
/// the calendar's month stepper — the switch itself never moves between views.
fn tasks_header(
    open: usize,
    active: View,
    controls: Option<AnyElement>,
    cx: &mut Context<Workspace>,
) -> Div {
    let mut right = div().ml_auto().flex().items_center().gap(px(8.)).min_w_0();
    if let Some(controls) = controls {
        right = right.child(controls);
    }
    right = right.child(task_tabs(cx, active));
    div()
        .flex_none()
        .h(px(crate::app::HEADER_H))
        .pl(px(16.))
        .pr(px(16. + crate::ui::header_right_inset()))
        .title_bar()
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b(px(1.))
        .border_color(Theme::line_border())
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(crate::settings::tr("任务", "Tasks")),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(Theme::text_caption())
                .child(crate::localized_format!("{} 项未完成", "{} open", open)),
        )
        .child(right)
}

/// List · Calendar · Board: one dataset in three layouts, switched in the page header the way
/// RustyFiles switches views — no sidebar rows of their own.
fn task_tabs(cx: &mut Context<Workspace>, active: View) -> AnyElement {
    let mut bar = div()
        .no_drag()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(Theme::line_border())
        .bg(Theme::bg_overlay());
    for (i, (view, label)) in [
        (View::Tasks, crate::settings::tr("列表", "List")),
        (View::Calendar, crate::settings::tr("日历", "Calendar")),
        (View::Board, crate::settings::tr("看板", "Board")),
    ]
    .into_iter()
    .enumerate()
    {
        let on = view == active;
        let probe = match view {
            View::Tasks => "task-tab-list",
            View::Calendar => "task-tab-calendar",
            _ => "task-tab-board",
        };
        bar = bar.child(
            div()
                .id(("task-tab", i))
                .relative()
                .h(px(22.))
                .px(px(10.))
                .min_w(px(58.))
                .justify_center()
                .rounded(px(6.))
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(if on {
                    Theme::text()
                } else {
                    Theme::text_caption()
                })
                .when(on, |d| {
                    d.bg(Theme::bg_body()).font_weight(FontWeight::MEDIUM)
                })
                .when(!on, |d| d.hover(|s| s.text_color(Theme::text())))
                .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| w.show_view(view, cx)))
                .child(label)
                .children(crate::devtools::anchor_probe(probe)),
        );
    }
    bar.into_any_element()
}

/// A lane's header: a dot in the lane's colour, its name, how many cards it holds, and the ×
/// that deletes a category lane.
fn lane_head(name: &str, dot: Hsla, count: usize, delete: Option<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(4.))
        .pt(px(2.))
        .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(dot))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.to_string()),
        )
        .child(
            div()
                .ml_auto()
                .h(px(18.))
                .min_w(px(18.))
                .px(px(5.))
                .rounded(px(9.))
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(Theme::line_border())
                .bg(Theme::bg_body())
                .text_size(px(10.5))
                .text_color(Theme::text_caption())
                .child(format!("{count}")),
        )
        .children(delete)
        .into_any_element()
}

/// The × on a category lane.
fn delete_cat_button(cx: &mut Context<Workspace>, name: String) -> AnyElement {
    let probe = format!("board-cat-del-{name}");
    div()
        .id(SharedString::from(format!("board-cat-del-{name}")))
        .relative()
        .flex_none()
        .size(px(18.))
        .rounded(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(Theme::bg_body()))
        .on_click(
            cx.listener(move |w, _: &gpui::ClickEvent, _, cx| w.board_delete_cat(name.clone(), cx)),
        )
        .child(crate::design::icon("x", 12., Theme::text_caption()))
        .children(crate::devtools::anchor_probe(probe))
        .into_any_element()
}

/// An empty lane still takes a drop: the pad is a target, and it says so.
fn drop_pad() -> AnyElement {
    div()
        .flex_none()
        .h(px(44.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(Theme::line_border())
        .text_size(px(10.5))
        .text_color(Theme::text_caption())
        .child(crate::settings::tr("拖到这里", "Drop here"))
        .into_any_element()
}

/// "Add a card" at the foot of a lane: a quiet row that opens the composer.
fn board_add_button(cx: &mut Context<Workspace>, index: usize, lane: LaneId) -> AnyElement {
    let probe = match &lane {
        LaneId::Date(c) => [
            "board-add-overdue",
            "board-add-today",
            "board-add-week",
            "board-add-later",
            "board-add-none",
        ][(*c).min(4)]
        .to_string(),
        LaneId::Category(n) => format!("board-add-cat-{n}"),
    };
    let _ = index;
    div()
        .id(("board-add", index))
        .relative()
        .flex_none()
        .h(px(30.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(7.))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(Theme::text_caption())
        .hover(|s| s.bg(Theme::bg_body()).text_color(Theme::text()))
        .on_click(cx.listener(move |w, _, window, cx| w.board_open_add(lane.clone(), window, cx)))
        .child(crate::design::icon("plus", 14., Theme::text_caption()))
        .child(crate::settings::tr("添加卡片", "Add a card"))
        .children(crate::devtools::anchor_probe(probe))
        .into_any_element()
}

/// "Add category" at the end of the lanes: a compact tile (a lane-width button would crowd the
/// row at five lanes) that opens the name composer.
fn board_add_category_button(cx: &mut Context<Workspace>) -> AnyElement {
    div()
        .id("board-add-cat")
        .relative()
        .flex_none()
        .size(px(38.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .border_1()
        .border_color(Theme::line_border())
        .cursor_pointer()
        .text_color(Theme::text_caption())
        .hover(|s| s.bg(Theme::bg_overlay()).text_color(Theme::text()))
        .tip(crate::settings::tr("添加分类", "Add category"), None)
        .on_click(cx.listener(|w, _, window, cx| w.board_open_cat(window, cx)))
        .child(crate::design::icon("plus", 16., Theme::text_caption()))
        .children(crate::devtools::anchor_probe("board-add-cat"))
        .into_any_element()
}

/// The composer for a new category: its name, then 添加 / 取消.
fn board_category_composer(cx: &mut Context<Workspace>, field: &Entity<TextField>) -> AnyElement {
    div()
        .flex_none()
        .w(px(220.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(Theme::primary())
        .bg(Theme::bg_overlay())
        .child(
            div()
                .rounded(px(8.))
                .border_1()
                .border_color(Theme::line_border())
                .bg(Theme::bg_body())
                .px(px(8.))
                .py(px(6.))
                .child(field.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .relative()
                        .child(
                            Button::primary("board-cat-save")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("添加", "Add"))
                                .on_click(cx.listener(|w, _, _, cx| w.board_cat_commit(cx))),
                        )
                        .children(crate::devtools::anchor_probe("board-cat-save")),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            Button::ghost("board-cat-cancel")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("取消", "Cancel"))
                                .on_click(cx.listener(|w, _, _, cx| w.board_cat_cancel(cx))),
                        )
                        .children(crate::devtools::anchor_probe("board-cat-cancel")),
                ),
        )
        .into_any_element()
}

/// The open composer: the card being typed, then 添加 / 取消.
fn board_composer(cx: &mut Context<Workspace>, field: &Entity<TextField>) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .rounded(px(8.))
                .border_1()
                .border_color(Theme::primary())
                .bg(Theme::bg_body())
                .px(px(8.))
                .py(px(6.))
                .child(field.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .relative()
                        .child(
                            Button::primary("board-add-save")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("添加", "Add"))
                                .on_click(
                                    cx.listener(|w, _, window, cx| w.board_commit(window, cx)),
                                ),
                        )
                        .children(crate::devtools::anchor_probe("board-add-save")),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            Button::ghost("board-add-cancel")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("取消", "Cancel"))
                                .on_click(cx.listener(|w, _, _, cx| w.board_cancel(cx))),
                        )
                        .children(crate::devtools::anchor_probe("board-add-cancel")),
                ),
        )
        .into_any_element()
}

/// One task as a board card: the tick square and title on top, then the card's due date,
/// priority and repeat from the line, and the note it lives in at the foot. A click ticks it,
/// a hold drags it to another lane.
fn board_card(
    cx: &mut Context<Workspace>,
    task: &Task,
    ix: usize,
    lane: LaneId,
    subs: &[Task],
    expanded: bool,
    pick: bool,
) -> AnyElement {
    let t2 = task.clone();
    let note = task
        .path
        .strip_suffix(".md")
        .unwrap_or(&task.path)
        .to_string();
    let ghost = DraggedTask {
        title: task.title.clone(),
        due: task.due.clone(),
        status: task.status.clone(),
        note: note.clone(),
        path: task.path.clone(),
        line: task.line,
    };
    let mut card = div()
        .id(("board-card", ix))
        .flex_none()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(Theme::line_border())
        .bg(Theme::bg_body())
        .cursor_pointer()
        .hover(|s| s.border_color(Theme::line_sheet()))
        .drag_over::<DraggedTask>(|s, _, _, _| s.border_color(Theme::primary()))
        .on_drop(cx.listener(move |w, d: &DraggedTask, _, cx| {
            w.reschedule(
                &d.path,
                d.line,
                d.due.as_deref(),
                d.status.as_deref(),
                lane.clone(),
                cx,
            )
        }))
        // Hold and move: the card follows the pointer, and the lane it lands on dates it.
        // A press that does not move is a click, and a click ticks.
        .on_drag(ghost, |d, _, _, cx| cx.new(|_| d.clone()))
        .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
            if let Some(t) = w.tasks.as_mut() {
                t.tick(&t2, cx);
            }
        }))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .mt(px(1.))
                        .size(px(14.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(Theme::line_sheet()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .child(task.title.clone()),
                ),
        );
    let today = Date::today();
    let mut meta = div().flex().flex_wrap().items_center().gap(px(6.));
    if !subs.is_empty() {
        let done = subs.iter().filter(|s| s.done).count();
        let total = subs.len();
        let all_done = done == total;
        let key = (task.path.clone(), task.line);
        meta = meta.child(
            div()
                .id(("board-card-subs", ix))
                .relative()
                .px(px(5.))
                .h(px(17.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .gap(px(3.))
                .cursor_pointer()
                .when(all_done, |d| {
                    d.bg(Theme::primary_fill_1()).text_color(Theme::primary())
                })
                .when(!all_done, |d| d.text_color(Theme::text_caption()))
                .hover(|s| s.bg(Theme::bg_overlay()))
                .on_click(cx.listener(move |w, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(t) = w.tasks.as_mut() {
                        t.toggle_card_subs(key.clone(), cx);
                    }
                }))
                .child(crate::design::icon(
                    "check",
                    10.,
                    if all_done {
                        Theme::primary()
                    } else {
                        Theme::text_caption()
                    },
                ))
                .child(format!("{done}/{total}"))
                .children(crate::devtools::anchor_probe(format!(
                    "board-card-subs-{ix}"
                ))),
        );
    }
    if let Some(d) = task.due.as_ref().map(|d| short_date(d)) {
        let over = task.due_date().is_some_and(|x| x < today);
        meta = meta.child(
            div()
                .px(px(5.))
                .h(px(17.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .text_size(px(10.))
                .when(over, |d| {
                    d.bg(crate::design::color::destructive_soft())
                        .text_color(Theme::danger())
                })
                .when(!over, |d| d.text_color(Theme::text_caption()))
                .child(d),
        );
    }
    if let Some(p) = task.priority {
        let (label, color) = match p {
            Priority::High => (crate::settings::tr("高", "High"), Theme::danger()),
            Priority::Med => (
                crate::settings::tr("中", "Medium"),
                crate::design::color::warning(),
            ),
            Priority::Low => (crate::settings::tr("低", "Low"), Theme::text_caption()),
        };
        meta = meta.child(
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .child(label),
        );
    }
    if let Some(r) = &task.repeat {
        meta = meta.child(
            div()
                .text_size(px(10.))
                .text_color(Theme::text_caption())
                .child(r.clone()),
        );
    }
    let has_repeat = task.repeat.is_some();
    let rep_path = task.path.clone();
    let rep_line = task.line;
    meta = meta.child(
        div()
            .id(("board-repeat", ix))
            .relative()
            .size(px(18.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(Theme::bg_overlay()))
            .on_click(cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                if let Some(t) = w.tasks.as_mut() {
                    t.toggle_repeat_pick(rep_path.clone(), rep_line, cx);
                }
            }))
            .tip(crate::settings::tr("重复", "Repeat"), None)
            .child(crate::design::icon(
                "sync-ring",
                12.,
                if has_repeat {
                    Theme::primary()
                } else {
                    Theme::text_caption()
                },
            ))
            .children(crate::devtools::anchor_probe(format!("board-repeat-{ix}"))),
    );
    card = card.child(meta);
    // The unfolded checklist: subtasks tickable right on the card, indented by their depth.
    if expanded && !subs.is_empty() {
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .pt(px(6.))
            .border_t(px(1.))
            .border_color(Theme::line_divider());
        for (j, sub) in subs.iter().enumerate() {
            let level = sub.depth.saturating_sub(task.depth).saturating_sub(1) as f32;
            let st = sub.clone();
            list = list.child(
                div()
                    .id(("board-sub-row", ix * 1000 + j))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(level * 10.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |w, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(t) = w.tasks.as_mut() {
                            t.tick(&st, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex_none()
                            .size(px(11.))
                            .rounded(px(3.))
                            .when(sub.done, |d| {
                                d.bg(Theme::primary())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                            })
                            .when(!sub.done, |d| {
                                d.border_1().border_color(Theme::line_sheet())
                            })
                            .when(sub.done, |d| {
                                d.child(crate::design::icon("check", 8., Theme::bg_body()))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(if sub.done {
                                Theme::text_caption()
                            } else {
                                Theme::text()
                            })
                            .child(sub.title.clone()),
                    )
                    .children(crate::devtools::anchor_probe(format!(
                        "board-sub-{}-{j}",
                        ix
                    ))),
            );
        }
        card = card.child(list);
    }
    if pick {
        card = card.child(
            div()
                .pt(px(6.))
                .border_t(px(1.))
                .border_color(Theme::line_divider())
                .child(repeat_picker(
                    cx,
                    task.repeat.as_deref(),
                    &task.path,
                    task.line,
                )),
        );
    }
    card.child(
        div()
            .w_full()
            .min_w_0()
            .truncate()
            .text_size(px(10.))
            .text_color(Theme::text_caption())
            .child(source_label(&task.path)),
    )
    .into_any_element()
}

/// A note path split for the row's source column: the folder as a dim caption and the
/// note beside it, with a daily note's date written the way a person reads it
/// (`Daily notes` · `18 Dec`). A file at the top of a folder has no folder part.
fn source_parts(path: &str) -> (Option<String>, String) {
    let p = path.strip_suffix(".md").unwrap_or(path);
    let (folder, note) = match p.rsplit_once('/') {
        Some((f, n)) => (Some(f.to_string()), n.to_string()),
        None => (None, p.to_string()),
    };
    let note = if Date::parse(&note).is_some() {
        short_date(&note)
    } else {
        note
    };
    (folder, note)
}

/// The same source as one caption line, for the board card's foot.
fn source_label(path: &str) -> String {
    match source_parts(path) {
        (Some(folder), note) => format!("{folder} · {note}"),
        (None, note) => note,
    }
}

/// Source: the folder dim, the note in the caption colour, right-aligned in the row.
fn source_el(path: &str) -> Div {
    let (folder, note) = source_parts(path);
    let mut el = div()
        .flex_none()
        .max_w(px(200.))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(4.))
        .text_size(px(11.))
        .overflow_hidden();
    if let Some(folder) = folder {
        el = el
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(Theme::text_caption())
                    .opacity(0.7)
                    .child(folder),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(Theme::text_caption())
                    .opacity(0.45)
                    .child("·"),
            );
    }
    el.child(
        div()
            .flex_none()
            .text_color(Theme::text_caption())
            .child(note),
    )
}

/// The `@due` a lane dates a task with: yesterday for Overdue, today, tomorrow, a week out,
/// and none for No date.
fn column_due(column: usize, today: Date) -> Option<String> {
    match column {
        0 => Some(today.add_days(-1).to_string()),
        1 => Some(today.to_string()),
        2 => Some(today.add_days(1).to_string()),
        3 => Some(today.add_days(7).to_string()),
        _ => None,
    }
}

/// The `@due` a card takes when dropped on `column`. `None` means the task is
/// already in that column and the drag changes nothing; `Some(None)` is "no
/// date". Each column dates a task at its own edge of the calendar: yesterday,
/// today, tomorrow, a week out.
fn column_date(column: usize, due: Option<Date>, today: Date) -> Option<Option<String>> {
    let in_column = match due {
        None => 4,
        Some(d) if d < today => 0,
        Some(d) if d == today => 1,
        Some(d) if d <= today.add_days(6) => 2,
        Some(_) => 3,
    };
    if in_column == column {
        return None;
    }
    Some(column_due(column, today))
}

/// A board card in the air: what the pointer carries while a card is dragged,
/// and what the ghost under it draws.
#[derive(Clone)]
struct DraggedTask {
    title: String,
    due: Option<String>,
    /// `@status(…)` on the line, so a drop can tell whether the card already sits in its lane.
    status: Option<String>,
    note: String,
    /// Where the task lives, for the write a drop makes.
    path: String,
    line: usize,
}

impl Render for DraggedTask {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut foot = div().flex().items_center().gap(px(6.));
        if let Some(d) = &self.due {
            foot = foot.child(
                div()
                    .text_size(px(10.))
                    .text_color(Theme::text_caption())
                    .child(short_date(d)),
            );
        }
        foot = foot.child(
            div()
                .flex_1()
                .truncate()
                .text_align(TextAlign::Right)
                .text_size(px(10.))
                .text_color(Theme::text_caption())
                .child(self.note.clone()),
        );
        div()
            .w(px(220.))
            .opacity(0.9)
            .flex()
            .flex_col()
            .gap(px(3.))
            .p(px(9.))
            .rounded(px(7.))
            .border_1()
            .border_color(Theme::primary())
            .bg(Theme::bg_overlay())
            .text_color(Theme::text())
            .font_family(crate::theme::ui_family())
            .child(div().text_size(px(12.)).child(self.title.clone()))
            .child(foot)
    }
}

/// One row of the list: a top-level task, or a subtask indented under its parent.
/// A task with subtasks carries a `done/total` pill; top-level rows also carry the
/// add-subtask `+` at the right, outside the clickable area so a click there opens
/// the composer instead of ticking the task.
fn task_list_row(
    cx: &mut Context<Workspace>,
    task: &Task,
    ix: usize,
    level: usize,
    progress: Option<(usize, usize)>,
    add_sub: bool,
) -> AnyElement {
    let t2 = task.clone();
    let due = task
        .due
        .as_ref()
        .filter(|d| !d.is_empty())
        .map(|d| short_date(d));
    let box_size = if level == 0 { 16. } else { 13. };
    let mut content = div()
        .id(("tasks-row", ix))
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
            if let Some(t) = w.tasks.as_mut() {
                t.tick(&t2, cx);
            }
        }))
        .child(
            div()
                .flex_none()
                .size(px(box_size))
                .rounded(px(4.))
                .border_1()
                .border_color(if level == 0 {
                    Theme::line_sheet()
                } else {
                    Theme::line_border()
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(if level == 0 { px(13.) } else { px(12.5) })
                .child(task.title.clone()),
        );
    if let Some((done, total)) = progress {
        let all_done = done == total;
        content = content.child(
            div()
                .flex_none()
                .h(px(16.))
                .px(px(5.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .bg(if all_done {
                    Theme::primary_fill_1()
                } else {
                    Theme::bg_overlay()
                })
                .text_size(px(10.))
                .text_color(if all_done {
                    Theme::primary()
                } else {
                    Theme::text_caption()
                })
                .child(format!("{done}/{total}")),
        );
    }
    if level == 0 {
        let has = task.repeat.is_some();
        let path = task.path.clone();
        let line = task.line;
        content = content.child(
            div()
                .id(("task-repeat", ix))
                .relative()
                .flex_none()
                .size(px(20.))
                .rounded(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(Theme::bg_overlay()))
                .on_click(cx.listener(move |w, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(t) = w.tasks.as_mut() {
                        t.toggle_repeat_pick(path.clone(), line, cx);
                    }
                }))
                .tip(crate::settings::tr("重复", "Repeat"), None)
                .child(crate::design::icon(
                    "sync-ring",
                    12.,
                    if has {
                        Theme::primary()
                    } else {
                        Theme::text_caption()
                    },
                ))
                .children(crate::devtools::anchor_probe(format!("task-repeat-{ix}"))),
        );
    }
    if let Some(r) = &task.repeat {
        content = content.child(
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(Theme::text_caption())
                .child(r.clone()),
        );
    }
    if let Some(d) = due {
        content = content.child(
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(Theme::text_caption())
                .child(d),
        );
    }
    if level == 0 {
        content = content.child(source_el(&task.path));
    }
    let mut row = div()
        .id(("tasks-row-block", ix))
        .flex_none()
        .h(px(if level == 0 { 36. } else { 32. }))
        .pl(px(16. + level as f32 * 20.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(2.))
        .border_t(px(1.))
        .border_color(Theme::line_divider())
        .hover(|s| s.bg(Theme::bg_overlay()))
        .child(content);
    if add_sub {
        let path = task.path.clone();
        let line = task.line;
        row = row.child(
            div()
                .id(("task-sub-add", ix))
                .relative()
                .flex_none()
                .size(px(24.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(Theme::bg_body()))
                .on_click(cx.listener(move |w, _: &gpui::ClickEvent, window, cx| {
                    if let Some(t) = w.tasks.as_mut() {
                        t.subtask_open(path.clone(), line, window, cx);
                    }
                }))
                .tip(crate::settings::tr("添加子任务", "Add a subtask"), None)
                .child(crate::design::icon("plus", 13., Theme::text_caption()))
                .children(crate::devtools::anchor_probe(format!("task-sub-add-{ix}"))),
        );
    }
    row.into_any_element()
}

/// The add-subtask composer: a field indented under its parent, then 添加 / 取消.
fn subtask_composer(
    cx: &mut Context<Workspace>,
    field: &Entity<TextField>,
    level: usize,
) -> AnyElement {
    div()
        .id("subtask-composer")
        .relative()
        .flex_none()
        .pl(px(16. + (level + 1) as f32 * 20.))
        .pr(px(16.))
        .py(px(6.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .rounded(px(7.))
                .border_1()
                .border_color(Theme::line_border())
                .bg(Theme::bg_overlay())
                .px(px(9.))
                .py(px(5.))
                .child(field.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .relative()
                        .child(
                            Button::primary("subtask-save")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("添加", "Add"))
                                .on_click(cx.listener(|w, _, window, cx| {
                                    if let Some(t) = w.tasks.as_mut() {
                                        t.subtask_commit(window, cx);
                                    }
                                })),
                        )
                        .children(crate::devtools::anchor_probe("subtask-save")),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            Button::ghost("subtask-cancel")
                                .sized(ButtonSize::Xs)
                                .label(crate::settings::tr("取消", "Cancel"))
                                .on_click(cx.listener(|w, _, _, cx| {
                                    if let Some(t) = w.tasks.as_mut() {
                                        t.subtask_cancel(cx);
                                    }
                                })),
                        )
                        .children(crate::devtools::anchor_probe("subtask-cancel")),
                ),
        )
        .children(crate::devtools::anchor_probe("subtask-composer"))
        .into_any_element()
}

/// The repeat picker: one chip per rule (`不重复` clears), the current rule lit.
fn repeat_picker(
    cx: &mut Context<Workspace>,
    rule: Option<&str>,
    path: &str,
    line: usize,
) -> AnyElement {
    let rules: [(&'static str, Option<&'static str>); 6] = [
        (crate::settings::tr("不重复", "No repeat"), None),
        (crate::settings::tr("每天", "Daily"), Some("daily")),
        (crate::settings::tr("工作日", "Weekdays"), Some("weekdays")),
        (crate::settings::tr("每周", "Weekly"), Some("weekly")),
        (crate::settings::tr("每月", "Monthly"), Some("monthly")),
        (crate::settings::tr("每年", "Yearly"), Some("yearly")),
    ];
    let mut row = div()
        .id("repeat-picker")
        .relative()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.));
    for (label, r) in rules {
        let on = r == rule;
        let p = path.to_string();
        row = row.child(
            div()
                .id(format!("repeat-pick-{}", r.unwrap_or("none")))
                .relative()
                .h(px(22.))
                .px(px(8.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .text_size(px(11.))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(Theme::primary_fill_1()).text_color(Theme::primary())
                })
                .when(!on, |d| {
                    d.text_color(Theme::text_caption())
                        .hover(|s| s.bg(Theme::bg_overlay()).text_color(Theme::text()))
                })
                .on_click(cx.listener(move |w, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(t) = w.tasks.as_mut() {
                        t.set_repeat(&p, line, r, cx);
                    }
                }))
                .child(label)
                .children(crate::devtools::anchor_probe(format!(
                    "repeat-pick-{}",
                    r.unwrap_or("none")
                ))),
        );
    }
    row.children(crate::devtools::anchor_probe("repeat-picker"))
        .into_any_element()
}

/// One task as the calendar's list shows it: the list's row, without the group
/// captions. A task with subtasks carries its `done/total` pill.
fn task_row(
    cx: &mut Context<Workspace>,
    task: &Task,
    due: String,
    progress: Option<(usize, usize)>,
) -> AnyElement {
    let t2 = task.clone();
    let has_repeat = task.repeat.is_some();
    let rep_path = task.path.clone();
    let rep_line = task.line;
    let mut row = div()
        .id(("tasks-cal-row", t2.line + t2.path.len() * 1000))
        .flex_none()
        .h(px(36.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_t(px(1.))
        .border_color(Theme::line_divider())
        .cursor_pointer()
        .hover(|s| s.bg(Theme::bg_overlay()))
        .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
            if let Some(t) = w.tasks.as_mut() {
                t.tick(&t2, cx);
            }
        }))
        .child(
            div()
                .flex_none()
                .size(px(16.))
                .rounded(px(4.))
                .border_1()
                .border_color(Theme::line_sheet()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .child(task.title.clone()),
        );
    if let Some((done, total)) = progress {
        let all_done = done == total;
        row = row.child(
            div()
                .flex_none()
                .h(px(16.))
                .px(px(5.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .bg(if all_done {
                    Theme::primary_fill_1()
                } else {
                    Theme::bg_overlay()
                })
                .text_size(px(10.))
                .text_color(if all_done {
                    Theme::primary()
                } else {
                    Theme::text_caption()
                })
                .child(format!("{done}/{total}")),
        );
    }
    row = row.child(
        div()
            .id(("cal-repeat", rep_line))
            .relative()
            .flex_none()
            .size(px(20.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(Theme::bg_overlay()))
            .on_click(cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                if let Some(t) = w.tasks.as_mut() {
                    t.toggle_repeat_pick(rep_path.clone(), rep_line, cx);
                }
            }))
            .tip(crate::settings::tr("重复", "Repeat"), None)
            .child(crate::design::icon(
                "sync-ring",
                12.,
                if has_repeat {
                    Theme::primary()
                } else {
                    Theme::text_caption()
                },
            )),
    );
    row.child(
        div()
            .flex_none()
            .text_size(px(11.))
            .text_color(Theme::text_caption())
            .child(due),
    )
    .child(source_el(&task.path))
    .into_any_element()
}

/// A month step: `‹` back, `›` on. Crossing a year rolls the month with it.
fn step_button(cx: &mut Context<Workspace>, glyph: &'static str, by: i64) -> AnyElement {
    let id = if by < 0 { "cal-prev" } else { "cal-next" };
    div()
        .id(id)
        .no_drag()
        .w(px(24.))
        .h(px(24.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .text_color(Theme::text_caption())
        .cursor_pointer()
        .hover(|s| s.bg(Theme::bg_overlay()))
        .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
            let today = Date::today();
            if let Some(t) = w.tasks.as_mut() {
                let (y, m) = t.month.unwrap_or((today.y, today.m));
                let mut m = m as i64 + by;
                let mut y = y;
                if m < 1 {
                    m = 12;
                    y -= 1
                }
                if m > 12 {
                    m = 1;
                    y += 1
                }
                t.month = Some((y, m as u32));
            }
            cx.notify();
        }))
        .child(glyph)
        .into_any_element()
}

/// Back to the month you are actually in.
fn today_button(cx: &mut Context<Workspace>) -> AnyElement {
    div()
        .id("cal-today")
        .no_drag()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .text_size(px(11.))
        .text_color(Theme::text_caption())
        .cursor_pointer()
        .hover(|s| s.bg(Theme::bg_overlay()))
        .on_click(cx.listener(|w, _: &gpui::ClickEvent, _, cx| {
            let today = Date::today();
            if let Some(t) = w.tasks.as_mut() {
                t.month = Some((today.y, today.m));
                t.day = Some(today);
            }
            cx.notify();
        }))
        .child(crate::settings::tr("今天", "Today"))
        .into_any_element()
}

/// The month names in the two languages, indexed by `Date::m - 1`.
const MONTHS_ZH: [&str; 12] = [
    "一月",
    "二月",
    "三月",
    "四月",
    "五月",
    "六月",
    "七月",
    "八月",
    "九月",
    "十月",
    "十一月",
    "十二月",
];
