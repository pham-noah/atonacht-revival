//! Two kinds of reminder, one loop: a document's date reminder (an `InlineReminder` on a page,
//! read live from the open document where there is one) and a task's (a task line with a due
//! date, planned over every open folder by `fdl_core::task_reminders`). One look for the whole
//! app over every window's pages, each reminder posted once however many windows show it. Until
//! the next one falls due, looked at least every minute (#497), and only what fell due since the
//! last look: not what was missed while the app was closed.
use crate::app::Workspace;
use crate::shared_store::SharedStore;
use fdl_core::task_index::TaskIndex;
use fdl_core::task_reminders as core;
use gpui::{App, AsyncApp, Entity};
use std::path::PathBuf;
use std::time::Duration;

struct Started;
impl gpui::Global for Started {}

/// The task side of the loop: an index per open folder (stamp-cached, so a scan costs a stat per
/// note rather than a parse), and the plan that index produced, remade at most once a minute.
#[derive(Default)]
struct Plans {
    indexes: Vec<(PathBuf, TaskIndex)>,
    refreshed: i64,
    reminders: Vec<core::Reminder>,
}
impl gpui::Global for Plans {}

/// One reminder that was posted, kept so a balloon missed on a fullscreen game is still known:
/// what it said, when, and the note it came from.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fired {
    /// Unix milliseconds.
    pub at: i64,
    pub title: String,
    pub body: String,
    /// The note to open, empty when the reminder belongs to no particular note.
    pub id: String,
}

/// How many fired reminders are kept: enough to cover a day away from the screen.
const KEPT: usize = 50;

fn fired_file() -> PathBuf {
    crate::store::Store::settings_dir().join("fired.json")
}

/// What fired, newest first.
pub fn fired() -> Vec<Fired> {
    let mut all: Vec<Fired> = std::fs::read(fired_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    all.sort_by_key(|f| -f.at);
    all
}

/// What fired, newest first, cut to `n` — for the page that lists them.
pub fn fired_recent(n: usize) -> Vec<Fired> {
    let mut all = fired();
    all.truncate(n);
    all
}

/// `HH:MM` in this machine's zone, for a fired reminder's row.
pub fn clock(at: i64) -> String {
    let (_, _, _, h, m) = crate::time::civil((at / 1000) as u64);
    format!("{h:02}:{m:02}")
}

/// Write `f` down as fired. The log is a convenience, so a disk that refuses is not an error
/// anyone hears about.
fn record(f: Fired) {
    let mut all = fired();
    if all
        .iter()
        .any(|x| x.at == f.at && x.title == f.title && x.body == f.body)
    {
        return;
    }
    all.insert(0, f);
    all.truncate(KEPT);
    let file = fired_file();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_vec_pretty(&all) {
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}

/// Once a launch, with the first window.
pub fn start(cx: &mut App) {
    if cx.has_global::<Started>() {
        return;
    }
    cx.set_global(Started);
    cx.set_global(Plans::default());
    cx.spawn(async |cx: &mut AsyncApp| {
        let mut last = crate::time::now_ms() as i64;
        loop {
            let next = cx.update(|cx| {
                let tasks = task_plan(cx, last)
                    .into_iter()
                    .find(|r| r.at > last)
                    .map(|r| r.at);
                let docs = workspaces(cx)
                    .iter()
                    .filter_map(|w| w.read(cx).next_reminder(last, cx))
                    .min();
                [tasks, docs].into_iter().flatten().min()
            });
            let wait = next.map_or(60_000, |t| (t - last).clamp(250, 60_000)) as u64;
            cx.background_executor()
                .timer(Duration::from_millis(wait))
                .await;
            let now = crate::time::now_ms() as i64;
            cx.update(|cx| {
                let _s = crate::devtools::span("reminders");
                let due: Vec<Vec<Due>> = workspaces(cx)
                    .iter()
                    .map(|w| w.read(cx).due_reminders(last, now, cx))
                    .collect();
                for (id, title, text) in once(due) {
                    record(Fired {
                        at: now,
                        title: title.clone(),
                        body: text.clone(),
                        id: id.clone(),
                    });
                    crate::app::notify_system_to(&title, &text, Some(id));
                }
                let posted: Vec<core::Reminder> = task_plan(cx, now)
                    .into_iter()
                    .filter(|r| last < r.at && r.at <= now)
                    .collect();
                for r in posted {
                    record(Fired {
                        at: now,
                        title: r.title.clone(),
                        body: r.body.clone(),
                        id: r.path.clone(),
                    });
                    crate::app::notify_system_to(&r.title, &r.body, Some(r.path));
                }
            });
            last = now;
        }
    })
    .detach();
    // A click on a balloon means "take me there", and a wait of up to a minute would feel broken.
    cx.spawn(async |cx: &mut AsyncApp| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(1000))
                .await;
            let Some(note) = crate::notify::take_clicked() else {
                continue;
            };
            cx.update(|cx| {
                for handle in cx
                    .windows()
                    .into_iter()
                    .filter_map(|h| h.downcast::<Workspace>())
                {
                    if handle
                        .update(cx, |w, window, cx| w.open_fired_note(&note, window, cx))
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
            });
        }
    })
    .detach();
}

/// Forget the plan a settings change made stale; the next look remakes it.
pub fn forget(cx: &mut App) {
    if cx.has_global::<Plans>() {
        cx.global_mut::<Plans>().refreshed = 0
    }
}

/// The task reminders of the next two weeks, over every open folder. Nothing when the switch is
/// off; otherwise the same plan is handed back for a minute, because scanning the vault is a
/// stat per note and the loop asks at least every minute anyway.
fn task_plan(cx: &mut App, now: i64) -> Vec<core::Reminder> {
    if !cx.has_global::<Plans>() {
        cx.set_global(Plans::default())
    }
    let settings = crate::settings::reminder_settings();
    if !settings.enabled {
        return Vec::new();
    }
    if now - cx.global::<Plans>().refreshed < 60_000 {
        return cx.global::<Plans>().reminders.clone();
    }
    let roots: Vec<PathBuf> = cx
        .global::<SharedStore>()
        .shown_tops()
        .into_iter()
        .map(|t| t.2)
        .collect();
    let reminders = {
        let plans = cx.global_mut::<Plans>();
        // A folder closed since the last plan takes its index with it.
        plans
            .indexes
            .retain(|(root, _)| roots.iter().any(|r| r == root));
        for root in &roots {
            if !plans.indexes.iter().any(|(r, _)| r == root) {
                plans
                    .indexes
                    .push((root.clone(), TaskIndex::new(root.clone())));
            }
        }
        let mut tasks = Vec::new();
        for (_, index) in plans.indexes.iter_mut() {
            tasks.extend(index.scan());
        }
        core::plan(&tasks, now, &settings, 14, 60)
    };
    let plans = cx.global_mut::<Plans>();
    plans.reminders = reminders.clone();
    plans.refreshed = now;
    reminders
}

/// A reminder that fell due on a page: its id, title, time and notification.
pub type Due = (String, String, i64, String);

/// What to post of each window's reminders due: each page's reminder once — its note, its title
/// and its notification — however many windows show the page.
fn once(windows: Vec<Vec<Due>>) -> Vec<(String, String, String)> {
    let mut seen: Vec<(String, i64, String)> = vec![];
    let mut post = vec![];
    for (id, title, at, text) in windows.into_iter().flatten() {
        let key = (id, at, text);
        if seen.contains(&key) {
            continue;
        }
        post.push((key.0.clone(), title, key.2.clone()));
        seen.push(key);
    }
    post
}

fn workspaces(cx: &App) -> Vec<Entity<Workspace>> {
    cx.windows()
        .into_iter()
        .filter_map(|w| w.downcast::<Workspace>()?.entity(cx).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fired_row_names_the_hour_locally() {
        // A fixed instant, read in this machine's zone: the clock the row shows.
        let at = crate::time::local_to_unix(2026, 12, 9, 9, 5) * 1000;
        assert_eq!(clock(at), "09:05");
    }

    #[test]
    fn two_windows_one_notification() {
        let due = |id: &str, at: i64| {
            (
                id.to_string(),
                format!("{id} title"),
                at,
                format!("Reminder {at}"),
            )
        };
        // Both windows show page a's reminder; window two also has b's and a second one of a's.
        let post = once(vec![
            vec![due("a", 10)],
            vec![due("a", 10), due("b", 10), due("a", 20)],
        ]);
        assert_eq!(
            post,
            [
                ("a".into(), "a title".into(), "Reminder 10".into()),
                ("b".into(), "b title".into(), "Reminder 10".into()),
                ("a".into(), "a title".into(), "Reminder 20".into()),
            ]
        );
        assert!(once(vec![vec![], vec![]]).is_empty());
    }
}
