//! Tasks: every open task in every note of the open folders, in five buckets.
//!
//! This page invents nothing about a task — `fdl_core::tasks` parses the lines and
//! `fdl_core::tasks::group` sorts them into overdue / today / this week / later /
//! no date. Ticking one goes through the store's own `toggle_task`, the same call
//! the CLI makes, so `@done(…)` is stamped and `@repeat` rolls over exactly once.

use crate::app::Workspace;
use crate::input::{TextField, TextFieldEvent};
use crate::shared_store::SharedStore;
use crate::theme::Theme;
use crate::ui::TitleBarExt;
use fdl_core::dates::{DAY_NAMES, Date, MONTHS};
use fdl_core::tasks::{self, RepeatFrom, Task};
use fdl_core::time::days_in_month;
use gpui::prelude::*;
use gpui::*;
use std::path::PathBuf;
use std::rc::Rc;

/// What one scan found, and what the page needs of it.
pub struct Tasks {
    tasks: Rc<Vec<Task>>,
    /// Notes read by that scan, for the caption above the list.
    notes: usize,
    scanning: bool,
    error: Option<String>,
    pub adding: Entity<TextField>,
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
        let focus = adding.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        // Enter in the field writes the task into today's note and clears the field;
        // Escape puts the keyboard back in the page.
        let subs = vec![
            cx.subscribe_in(&adding, window, |w, _, ev: &TextFieldEvent, _, cx| {
                if matches!(ev, TextFieldEvent::Submit) {
                    if let Some(t) = w.tasks.as_mut() {
                        t.add(cx);
                    }
                }
            }),
        ];
        let mut this = Self {
            tasks: Rc::new(vec![]),
            notes: 0,
            scanning: false,
            error: None,
            adding,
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
        let today = Date::today();
        let dir = fdl_core::daily::DEFAULT_DIR;
        let rel = fdl_core::daily::path(dir, today);
        self.adding.update(cx, |f, cx| f.set_text("", cx));
        let result = crate::tasks_page::write_to_note(cx, &rel, move |content| {
            let content = if content.is_empty() {
                fdl_core::daily::new_note(today, None)
            } else {
                content.to_string()
            };
            tasks::add(&content, &text, "Plan")
        });
        if let Err(e) = result {
            self.error = Some(format!("{e}"));
        }
        self.rescan(cx);
        cx.notify();
    }
}

/// Today as a task line writes it (`2026-12-09`).
pub(crate) fn today_str() -> String {
    Date::today().to_string()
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
            if let Ok(id) = s.open_local(&abs) {
                if let Some(f) = f.take() {
                    out = Some(f(s, &id));
                }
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
        let groups = tasks::group(&t.tasks, today);

        let mut page = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(Theme::bg_body())
            .text_color(Theme::text());

        // The header: what this is, how much of it, and the field that adds one.
        // The header is this page's title bar: holding it moves the window (no tab strip is
        // drawn while one tab is open, so the page owes the window its drag area).
        page = page.child(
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
                        .child("Tasks"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Theme::text_caption())
                        .child(crate::localized_format!(
                            "{} 项未完成",
                            "{} open",
                            groups.open()
                        )),
                )
                .child(
                    div()
                        .ml_auto()
                        .no_drag()
                        .w(px(260.))
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(Theme::line_border())
                        .child(t.adding.clone()),
                ),
        );

        let mut list = div().id("tasks-list").flex_1().min_h_0().flex().flex_col();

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
            list = list.child(
                div()
                    .flex_none()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Theme::text_caption())
                    .child(title),
            );
            for task in tasks {
                let ix = rows;
                rows += 1;
                let t2 = task.clone();
                let path = task.path.clone();
                let caption = path.strip_suffix(".md").unwrap_or(&path).to_string();
                let due = task
                    .due
                    .as_ref()
                    .filter(|d| !d.is_empty())
                    .map(|d| short_date(d));
                let mut row = div()
                    .id(("tasks-row", ix))
                    .flex_none()
                    .h(px(34.))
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
                            .size(px(14.))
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
                if let Some(r) = &task.repeat {
                    row = row.child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(Theme::text_caption())
                            .child(r.clone()),
                    );
                }
                if let Some(d) = due {
                    row = row.child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(Theme::text_caption())
                            .child(d),
                    );
                }
                row = row.child(
                    div()
                        .flex_none()
                        .w(px(150.))
                        .truncate()
                        .text_align(TextAlign::Right)
                        .text_size(px(11.))
                        .text_color(Theme::text_caption())
                        .child(caption),
                );
                list = list.child(row);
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
/// A date as the row shows it: `8 Dec`, not the file's `2026-12-08`.
fn short_date(due: &str) -> String {
    match Date::parse(due) {
        Some(d) => d.short_long().split(", ").nth(1).unwrap_or(due).to_string(),
        None => due.to_string(),
    }
}

/// 日历 and 看板, over the same scan as the list: one dataset, three ways to see
/// it. Both are made of the same parts — hairline rows, quiet captions, the
/// window's own colours — so they read as pages of this app, not widgets.
impl Workspace {
    /// A card dropped on `column`: give the task the date that column stands
    /// for — overdue is yesterday, today is today, this week tomorrow, later a
    /// week out — and take `@due` away for "no date". A task already in that
    /// column stays where it is. Everything else on the line is written back
    /// as it was, through the store, like a tick.
    fn reschedule(
        &mut self,
        path: &str,
        line: usize,
        due: Option<&str>,
        column: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(wanted) = column_date(column, due.and_then(Date::parse), Date::today()) else {
            return;
        };
        let (path, edit) = (
            path.to_string(),
            tasks::TaskEdit {
                due: Some(wanted),
                ..Default::default()
            },
        );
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

        // What falls on each day of this month, counted once.
        let mut counts: std::collections::HashMap<Date, usize> = std::collections::HashMap::new();
        for task in t.tasks.iter() {
            if let Some(d) = task.due_date() {
                if d.y == y && d.m == m {
                    *counts.entry(d).or_default() += 1;
                }
            }
        }
        let of_day: Vec<Task> = t
            .tasks
            .iter()
            .filter(|x| x.due_date() == Some(day))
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
        for d in DAY_NAMES.iter() {
            head = head.child(
                div()
                    .flex_1()
                    .pl(px(8.))
                    .text_size(px(10.))
                    .text_color(Theme::text_caption())
                    .child(&d[..3]),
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
                    grid = grid.child(
                        div()
                            .flex_none()
                            .flex()
                            .child(div().flex_1().flex().flex_col())
                            .children(row),
                    );
                    row = Vec::new();
                }
                continue;
            }
            let date = Date::new(y, m, n as u32);
            let here = date == day;
            let is_today = date == today;
            if here {
                cell = cell.bg(Theme::bg_overlay());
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
        page = page.child(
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
                        .child(crate::settings::tr("日历", "Calendar")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Theme::text_caption())
                        .child(format!("{month_name} {y}")),
                )
                .child(
                    div()
                        .no_drag()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(step_button(cx, "‹", -1))
                        .child(step_button(cx, "›", 1)),
                )
                .child(today_button(cx)),
        );
        page = page.child(div().flex_none().px(px(16.)).pt(px(12.)).child(grid));
        page = page.child(
            div()
                .flex_none()
                .px(px(16.))
                .h(px(34.))
                .flex()
                .items_center()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(day.long()),
                ),
        );

        let mut list = div().flex_1().min_h_0().flex().flex_col();
        if of_day.is_empty() {
            list = list.child(
                div()
                    .px(px(16.))
                    .py(px(8.))
                    .text_size(px(12.))
                    .text_color(Theme::text_caption())
                    .child(crate::settings::tr(
                        "这一天没有任务",
                        "Nothing due this day",
                    )),
            );
        }
        for task in of_day {
            list = list.child(task_row(
                cx,
                &task,
                short_date(&task.due.clone().unwrap_or_default()),
            ));
        }
        page.child(list).into_any_element()
    }

    /// 看板: the five buckets as columns, a card per task. A card is the task
    /// itself: click it to tick it, and the note it lives in is on the card.
    pub(crate) fn render_board(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = Date::today();
        let Some(t) = self.task_state(window, cx) else {
            return div().into_any_element();
        };
        let groups = tasks::group(&t.tasks, today);
        let columns: [(&str, &Vec<Task>); 5] = [
            (crate::settings::tr("逾期", "Overdue"), &groups.overdue),
            (crate::settings::tr("今天", "Today"), &groups.today),
            (crate::settings::tr("本周", "This week"), &groups.week),
            (crate::settings::tr("以后", "Later"), &groups.later),
            (crate::settings::tr("无日期", "No date"), &groups.no_date),
        ];

        let mut board = div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(12.))
            .px(px(16.))
            .pt(px(12.));
        let mut ix = 0usize;
        for (column, (name, bucket)) in columns.into_iter().enumerate() {
            // A column is a drop target: dropping a card on it moves the task's `@due` to that
            // column's date, through the same store write as a tick.
            let mut col = div()
                .id(("board-col", column))
                .flex_1()
                .min_w(px(140.))
                .flex()
                .flex_col()
                .rounded(px(8.))
                .border_1()
                .border_color(transparent_black())
                .p(px(4.))
                .gap(px(6.))
                .drag_over::<DraggedTask>(|s, _, _, _| s.border_color(Theme::primary()))
                .on_drop(cx.listener(move |w, d: &DraggedTask, _, cx| {
                    w.reschedule(&d.path, d.line, d.due.as_deref(), column, cx)
                }));
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pb(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Theme::text_caption())
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(Theme::text_caption())
                            .child(format!("{}", bucket.len())),
                    ),
            );
            for task in bucket {
                let note = task
                    .path
                    .strip_suffix(".md")
                    .unwrap_or(&task.path)
                    .to_string();
                let due = task.due.as_ref().map(|d| short_date(d));
                let t2 = task.clone();
                // The raw `@due`, not its display form: a drop compares it with today.
                let ghost = DraggedTask {
                    title: task.title.clone(),
                    due: task.due.clone(),
                    note: note.clone(),
                    path: task.path.clone(),
                    line: task.line,
                };
                let card = div()
                    .id(("board-card", ix))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .p(px(9.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(Theme::line_border())
                    .bg(Theme::bg_overlay())
                    .cursor_pointer()
                    .hover(|s| s.bg(Theme::bg_overlay()).border_color(Theme::line_sheet()))
                    .drag_over::<DraggedTask>(|s, _, _, _| s.border_color(Theme::primary()))
                    .on_drop(cx.listener(move |w, d: &DraggedTask, _, cx| {
                        w.reschedule(&d.path, d.line, d.due.as_deref(), column, cx)
                    }))
                    // Hold and move: the card follows the pointer, and the column it lands on
                    // dates it. A press that does not move is a click, and a click ticks.
                    .on_drag(ghost, |d, _, _, cx| cx.new(|_| d.clone()))
                    .on_click(cx.listener(move |w, _: &gpui::ClickEvent, _, cx| {
                        if let Some(t) = w.tasks.as_mut() {
                            t.tick(&t2, cx);
                        }
                    }))
                    .child(div().text_size(px(12.)).child(task.title.clone()));
                let mut foot = div().flex().items_center().gap(px(6.));
                if let Some(d) = due {
                    foot = foot.child(
                        div()
                            .text_size(px(10.))
                            .text_color(Theme::text_caption())
                            .child(d),
                    );
                }
                foot = foot.child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_align(TextAlign::Right)
                        .text_size(px(10.))
                        .text_color(Theme::text_caption())
                        .child(note),
                );
                col = col.child(card.child(foot));
                ix += 1;
            }
            board = board.child(col);
        }

        let mut page = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .bg(Theme::bg_body())
            .text_color(Theme::text());
        page = page.child(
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
                        .child(crate::settings::tr("看板", "Board")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Theme::text_caption())
                        .child(crate::localized_format!(
                            "{} 项未完成",
                            "{} open",
                            groups.open()
                        )),
                ),
        );
        page.child(board).into_any_element()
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
    let date = match column {
        0 => Some(today.add_days(-1)),
        1 => Some(today),
        2 => Some(today.add_days(1)),
        3 => Some(today.add_days(7)),
        _ => None,
    };
    Some(date.map(|d| d.to_string()))
}

/// A board card in the air: what the pointer carries while a card is dragged,
/// and what the ghost under it draws.
#[derive(Clone)]
struct DraggedTask {
    title: String,
    due: Option<String>,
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
            .w(px(180.))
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

/// One task as the calendar's list shows it: the list's row, without the group
/// captions.
fn task_row(cx: &mut Context<Workspace>, task: &Task, due: String) -> AnyElement {
    let t2 = task.clone();
    let note = task
        .path
        .strip_suffix(".md")
        .unwrap_or(&task.path)
        .to_string();
    div()
        .id(("tasks-cal-row", t2.line + t2.path.len() * 1000))
        .flex_none()
        .h(px(34.))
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
                .size(px(14.))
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
        )
        .child(
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(Theme::text_caption())
                .child(due),
        )
        .child(
            div()
                .flex_none()
                .w(px(150.))
                .truncate()
                .text_align(TextAlign::Right)
                .text_size(px(11.))
                .text_color(Theme::text_caption())
                .child(note),
        )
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
