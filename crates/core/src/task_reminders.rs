//! Task reminders: which tasks ask to be announced, and when.
//!
//! A task carries its own date, `@due(2026-12-10)`, and optionally its own hour,
//! `@at(18:00)`; a task with a date alone goes off at the app's reminder time.
//! This module is the plan and nothing else — no I/O, no clock of its own, no
//! notification. The app hands it every task it can see and a "now", and gets
//! back the reminders falling in the next `horizon` days, soonest first. Posting
//! them is `crate::reminders`' one loop, the same one document reminders use.
//!
//! Two rules come from Atonacht's `src/lib/reminders.ts`, ported rather than
//! re-invented: a reminder never lands inside the atonacht window (it waits for the
//! window to end, that day or the next morning — nothing is dropped), and only
//! tasks that are still open with a date remind; an overdue task is silent, as
//! it was there.

use crate::dates::{Date, MONTHS};
use crate::tasks::Task;
use crate::time;

/// What the app's settings say about task reminders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    /// The hour for tasks that carry only a date, `HH:MM`.
    pub time: String,
    /// How many days before the due date the reminder goes off: 0 or 1.
    pub days_before: i64,
    /// Nothing is announced inside these hours; a reminder that lands there waits
    /// for `atonacht_to`. The window may cross midnight.
    pub atonacht_from: String,
    pub atonacht_to: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            time: "09:00".into(),
            days_before: 0,
            atonacht_from: "22:00".into(),
            atonacht_to: "07:00".into(),
        }
    }
}

/// One reminder to post: a stable id (so a changed plan replaces the old one
/// rather than adding a second), when it goes off, and what the notification says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub id: u32,
    /// Unix milliseconds.
    pub at: i64,
    pub title: String,
    pub body: String,
    /// The note the task came from, so the notification can open it.
    pub path: String,
}

/// Stable positive 31-bit id from a string (FNV-1a), so the same task on the same
/// day has the same id in every window and after a restart.
pub fn hash_id(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h & 0x7fff_ffff
}

/// `HH:MM` as minutes after midnight; anything unreadable is midnight.
pub fn minutes_of(hhmm: &str) -> i64 {
    let mut it = hhmm.split(':');
    let h: i64 = it.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let m: i64 = it.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    (h.clamp(0, 23)) * 60 + m.clamp(0, 59)
}

/// True when `hhmm` is inside the atonacht window, which may cross midnight.
pub fn in_atonacht_hours(hhmm: &str, s: &Settings) -> bool {
    let (from, to) = (minutes_of(&s.atonacht_from), minutes_of(&s.atonacht_to));
    let t = minutes_of(hhmm);
    if from == to {
        return false;
    }
    if from < to {
        t >= from && t < to
    } else {
        t >= from || t < to
    }
}

/// The same instant, held back until the atonacht window has ended.
pub fn after_atonacht_hours(at: i64, s: &Settings) -> i64 {
    let secs = at.div_euclid(1000) as u64;
    let (y, mo, d, h, mi) = time::civil(secs);
    if !in_atonacht_hours(&format!("{h:02}:{mi:02}"), s) {
        return at;
    }
    let (th, tm) = (
        minutes_of(&s.atonacht_to) / 60,
        minutes_of(&s.atonacht_to) % 60,
    );
    let mut out = time::local_to_unix(y, mo, d, th as u32, tm as u32) * 1000;
    // a wake-up time already gone today means tomorrow morning
    if out <= at {
        out += 86_400_000;
    }
    out
}

/// Unix milliseconds of a local date and hour, `HH:MM`.
pub fn at_ms(date: Date, hhmm: &str) -> i64 {
    let min = minutes_of(hhmm);
    time::local_to_unix(date.y, date.m, date.d, (min / 60) as u32, (min % 60) as u32) * 1000
}

/// What the notification says under the task's title.
pub fn body(days_before: i64, due: &str) -> String {
    let short = Date::parse(due)
        .map(|d| format!("{} {}", d.d, &MONTHS[d.m as usize - 1][..3]))
        .unwrap_or_else(|| due.to_string());
    if days_before >= 1 {
        format!("Due tomorrow, {short}")
    } else {
        "Due today".to_string()
    }
}

/// Everything that should go off between `now` and `horizon_days` from now,
/// soonest first, at most `max` of them.
pub fn plan(
    tasks: &[Task],
    now: i64,
    s: &Settings,
    horizon_days: i64,
    max: usize,
) -> Vec<Reminder> {
    if !s.enabled {
        return Vec::new();
    }
    let end = now + horizon_days * 86_400_000;
    let mut out = Vec::new();
    for t in tasks {
        if t.done {
            continue;
        }
        let Some(due) = t.due.as_deref().and_then(Date::parse) else {
            continue;
        };
        // a task can name its own time; otherwise the default time applies
        let time = t.at.clone().unwrap_or_else(|| s.time.clone());
        let at = after_atonacht_hours(at_ms(due.add_days(-s.days_before), &time), s);
        if at <= now || at > end {
            continue;
        }
        let id = hash_id(&format!(
            "task|{}|{}|{}|{}|{}",
            t.path,
            t.title,
            t.due.as_deref().unwrap_or_default(),
            s.days_before,
            time
        ));
        out.push(Reminder {
            id,
            at,
            title: t.title.clone(),
            body: body(s.days_before, t.due.as_deref().unwrap_or_default()),
            path: t.path.clone(),
        });
    }
    out.sort_by_key(|r| r.at);
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::parse_tasks;

    fn settings() -> Settings {
        Settings::default()
    }

    /// A local date-hour in this machine's zone, as the plan writes it.
    fn local(y: i64, m: u32, d: u32, h: u32, mi: u32) -> i64 {
        time::local_to_unix(y, m, d, h, mi) * 1000
    }

    fn tasks(note: &str) -> Vec<Task> {
        parse_tasks("Plan.md", note)
    }

    #[test]
    fn only_open_tasks_with_a_date_remind() {
        let all = tasks(concat!(
            "- [ ] ship it @due(2026-12-10)\n",
            "- [x] already done @due(2026-12-10) @done(2026-12-09)\n",
            "- [ ] no date at all\n",
            "- [ ] bad date @due(2026-02-30)\n",
        ));
        let now = local(2026, 12, 9, 12, 0);
        let plan = plan(&all, now, &settings(), 14, 60);
        assert_eq!(plan.len(), 1, "{plan:?}");
        assert_eq!(plan[0].title, "ship it");
        assert_eq!(plan[0].at, local(2026, 12, 10, 9, 0));
        assert_eq!(plan[0].body, "Due today");
    }

    #[test]
    fn a_task_can_name_its_own_hour() {
        let all = tasks("- [ ] call mum @due(2026-12-10) @at(18:30)\n");
        let now = local(2026, 12, 9, 12, 0);
        assert_eq!(
            plan(&all, now, &settings(), 14, 60)[0].at,
            local(2026, 12, 10, 18, 30)
        );
    }

    #[test]
    fn the_day_before_says_tomorrow() {
        let all = tasks("- [ ] renew the passport @due(2026-12-18)\n");
        let now = local(2026, 12, 9, 12, 0);
        let mut s = settings();
        s.days_before = 1;
        let plan = plan(&all, now, &s, 14, 60);
        assert_eq!(plan[0].at, local(2026, 12, 17, 9, 0));
        assert_eq!(plan[0].body, "Due tomorrow, 18 Dec");
    }

    #[test]
    fn overdue_and_far_off_are_silent() {
        let all = tasks("- [ ] late @due(2026-12-01)\n- [ ] far @due(2027-03-01)\n");
        let now = local(2026, 12, 9, 12, 0);
        assert!(plan(&all, now, &settings(), 14, 60).is_empty());
        // the far one is simply outside the horizon, and comes in when it grows
        assert_eq!(plan(&all, now, &settings(), 200, 60).len(), 1);
    }

    #[test]
    fn the_atonacht_window_holds_a_reminder_back_instead_of_dropping_it() {
        let s = settings();
        assert!(in_atonacht_hours("22:00", &s));
        assert!(in_atonacht_hours("23:30", &s));
        assert!(in_atonacht_hours("06:59", &s));
        assert!(!in_atonacht_hours("07:00", &s));
        assert!(!in_atonacht_hours("21:59", &s));
        // before midnight today: tomorrow morning
        assert_eq!(
            after_atonacht_hours(local(2026, 12, 9, 23, 30), &s),
            local(2026, 12, 10, 7, 0)
        );
        // after midnight already: this morning
        assert_eq!(
            after_atonacht_hours(local(2026, 12, 9, 6, 0), &s),
            local(2026, 12, 9, 7, 0)
        );
        // outside the window nothing moves
        assert_eq!(
            after_atonacht_hours(local(2026, 12, 9, 9, 0), &s),
            local(2026, 12, 9, 9, 0)
        );
        // a window that does not cross midnight
        let s = Settings {
            atonacht_from: "12:00".into(),
            atonacht_to: "13:00".into(),
            ..settings()
        };
        assert_eq!(
            after_atonacht_hours(local(2026, 12, 9, 12, 30), &s),
            local(2026, 12, 9, 13, 0)
        );
        // and a window with no length is no window
        let s = Settings {
            atonacht_from: "09:00".into(),
            atonacht_to: "09:00".into(),
            ..settings()
        };
        assert!(!in_atonacht_hours("09:00", &s));
    }

    #[test]
    fn the_same_task_gets_the_same_id_and_a_changed_plan_a_new_one() {
        let all = tasks(
            "- [ ] call mum @due(2026-12-10) @at(18:30)\n- [ ] pay rent @due(2026-12-10) @at(18:30)\n",
        );
        let now = local(2026, 12, 9, 12, 0);
        let first = plan(&all, now, &settings(), 14, 60);
        assert_eq!(first, plan(&all, now, &settings(), 14, 60));
        assert_ne!(first[0].id, first[1].id);
        assert_ne!(
            first[0].id,
            hash_id("task|Plan.md|call mum|2026-12-10|0|09:00")
        );
        assert_eq!(
            first[0].id,
            hash_id("task|Plan.md|call mum|2026-12-10|0|18:30")
        );
    }

    #[test]
    fn off_means_nothing_is_planned() {
        let all = tasks("- [ ] call mum @due(2026-12-10)\n");
        let now = local(2026, 12, 9, 12, 0);
        let s = Settings {
            enabled: false,
            ..settings()
        };
        assert!(plan(&all, now, &s, 14, 60).is_empty());
    }

    #[test]
    fn soonest_first_and_at_most_max() {
        let all = tasks(concat!(
            "- [ ] third @due(2026-12-12)\n",
            "- [ ] first @due(2026-12-10)\n",
            "- [ ] second @due(2026-12-11)\n",
        ));
        let now = local(2026, 12, 9, 12, 0);
        let sorted = plan(&all, now, &settings(), 14, 60);
        assert_eq!(
            sorted.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(),
            ["first", "second", "third"]
        );
        assert_eq!(plan(&all, now, &settings(), 14, 2).len(), 2);
    }
}
