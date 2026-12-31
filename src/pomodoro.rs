//! 番茄钟: focus blocks and the breaks between them.
//!
//! One timer for the whole app: the state lives in `STATE`, the page reads a `Snapshot`, and one
//! loop (`start`, with the first window) ticks it — waking at most every 250 ms while running —
//! posts the system notification when a block ends (`app::notify_system`, as task reminders do)
//! and repaints the windows. Lengths are preferences (`pomodoro_*`); focus blocks finished
//! today are kept in `<settings>/pomodoro.json` so a restart keeps the day's count.

use crate::app::Workspace;
use crate::design::{Button, Progress};
use crate::settings::{self, prefs, tr};
use crate::theme::Theme;
use crate::ui::TitleBarExt;
use gpui::prelude::FluentBuilder;
use gpui::prelude::*;
use gpui::*;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The lengths the page offers, in minutes (and focuses to a long break).
pub const FOCUS_MIN: [u32; 4] = [15, 25, 45, 60];
pub const SHORT_MIN: [u32; 4] = [3, 5, 10, 15];
pub const LONG_MIN: [u32; 4] = [10, 15, 20, 30];
pub const ROUNDS: [u32; 4] = [2, 3, 4, 6];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Short,
    Long,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Focus => tr("专注", "Focus"),
            Phase::Short => tr("短休息", "Short break"),
            Phase::Long => tr("长休息", "Long break"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub focus: u32,
    pub short: u32,
    pub long: u32,
    pub rounds: u32,
}

impl Plan {
    fn minutes(self, phase: Phase) -> u32 {
        match phase {
            Phase::Focus => self.focus,
            Phase::Short => self.short,
            Phase::Long => self.long,
        }
        .clamp(1, 180)
    }
    fn ms(self, phase: Phase) -> i64 {
        self.minutes(phase) as i64 * 60_000
    }
    fn sanitized(mut self) -> Self {
        self.focus = self.focus.clamp(1, 180);
        self.short = self.short.clamp(1, 180);
        self.long = self.long.clamp(1, 180);
        self.rounds = self.rounds.clamp(1, 12);
        self
    }
}

/// What the page draws: copied under the lock, so a frame never holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub phase: Phase,
    pub running: bool,
    pub left_ms: i64,
    /// How long the current phase was set up to be.
    pub total_ms: i64,
    /// Focus blocks finished in this cycle, and how many a cycle holds.
    pub round: u32,
    pub rounds: u32,
    pub done_today: u32,
    pub plan: Plan,
}

/// A block that just ended, as the notification says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finished {
    Focus,
    Short,
    Long,
}

/// What a tick found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticked {
    Idle,
    Same,
    Second,
    Finished(Finished),
}

struct State {
    plan: Plan,
    phase: Phase,
    running: bool,
    /// Time left while paused, and at rest.
    left_ms: i64,
    /// How long this phase was set up to be (the progress bar's whole).
    phase_total: i64,
    /// Wall-clock ms when the running phase ends.
    ends_at: i64,
    round: u32,
    done_today: u32,
    day: String,
    shown_sec: i64,
}

impl State {
    fn new(plan: Plan, day: String, done_today: u32) -> Self {
        let plan = plan.sanitized();
        let total = plan.ms(Phase::Focus);
        State {
            plan,
            phase: Phase::Focus,
            running: false,
            left_ms: total,
            phase_total: total,
            ends_at: 0,
            round: 0,
            done_today,
            day,
            shown_sec: -1,
        }
    }
    fn total(&self) -> i64 {
        self.phase_total
    }
    fn left(&self, now: i64) -> i64 {
        if self.running {
            (self.ends_at - now).max(0)
        } else {
            self.left_ms.max(0)
        }
    }
    fn start(&mut self, now: i64) {
        if self.running {
            return;
        }
        if self.left_ms <= 0 {
            self.left_ms = self.total();
        }
        self.ends_at = now + self.left_ms;
        self.running = true;
        self.shown_sec = -1;
    }
    fn pause(&mut self, now: i64) {
        if !self.running {
            return;
        }
        self.left_ms = (self.ends_at - now).max(0);
        self.running = false;
        self.shown_sec = -1;
    }
    fn reset(&mut self) {
        self.phase = Phase::Focus;
        self.running = false;
        self.phase_total = self.plan.ms(Phase::Focus);
        self.left_ms = self.phase_total;
        self.shown_sec = -1;
    }
    /// Skip the rest of this block: a focus block skipped is not counted, and the next block
    /// starts the way a finished one does.
    fn skip(&mut self, now: i64) -> (Finished, Option<(String, u32)>) {
        self.advance(now, false)
    }
    /// End the phase at `now`. A focus block ends into a break that starts by itself; a break
    /// ends into the next focus block, waiting for Start. `counted` adds a finished focus block
    /// to the cycle and the day. Returns the block that ended and the day's count when it changed.
    fn advance(&mut self, now: i64, counted: bool) -> (Finished, Option<(String, u32)>) {
        let mut saved = None;
        let ended = match self.phase {
            Phase::Focus => {
                if counted {
                    let day = fdl_core::dates::Date::today().to_string();
                    if self.day != day {
                        self.day = day;
                        self.done_today = 0;
                    }
                    self.done_today += 1;
                    self.round += 1;
                    saved = Some((self.day.clone(), self.done_today));
                }
                self.phase = if self.round >= self.plan.rounds {
                    Phase::Long
                } else {
                    Phase::Short
                };
                self.phase_total = self.plan.ms(self.phase);
                self.running = true;
                self.left_ms = self.phase_total;
                self.ends_at = now + self.phase_total;
                Finished::Focus
            }
            phase => {
                if phase == Phase::Long {
                    self.round = 0;
                }
                self.phase = Phase::Focus;
                self.running = false;
                self.phase_total = self.plan.ms(Phase::Focus);
                self.left_ms = self.phase_total;
                if phase == Phase::Long {
                    Finished::Long
                } else {
                    Finished::Short
                }
            }
        };
        self.shown_sec = -1;
        (ended, saved)
    }
    fn tick(&mut self, now: i64) -> (Ticked, Option<(String, u32)>) {
        if !self.running {
            return (Ticked::Idle, None);
        }
        if now >= self.ends_at {
            let (ended, saved) = self.advance(now, true);
            return (Ticked::Finished(ended), saved);
        }
        let sec = (self.ends_at - now + 999) / 1000;
        if sec != self.shown_sec {
            self.shown_sec = sec;
            (Ticked::Second, None)
        } else {
            (Ticked::Same, None)
        }
    }
    fn change_plan(&mut self, plan: Plan) {
        let old_total = self.total();
        self.plan = plan.sanitized();
        if !self.running && self.left_ms == old_total {
            // At rest: the whole phase takes the new length. Paused part-way keeps its place.
            self.phase_total = self.plan.ms(self.phase);
            self.left_ms = self.phase_total;
        }
    }
    fn snapshot(&self, now: i64) -> Snapshot {
        Snapshot {
            phase: self.phase,
            running: self.running,
            left_ms: self.left(now),
            total_ms: self.total(),
            round: self.round,
            rounds: self.plan.rounds,
            done_today: self.done_today,
            plan: self.plan,
        }
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn plan_now() -> Plan {
    let p = prefs();
    Plan {
        focus: p.pomodoro_focus,
        short: p.pomodoro_short,
        long: p.pomodoro_long,
        rounds: p.pomodoro_rounds,
    }
    .sanitized()
}

fn now_ms() -> i64 {
    crate::time::now_ms() as i64
}

fn today() -> String {
    fdl_core::dates::Date::today().to_string()
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    day: String,
    done: u32,
}

fn saved_path() -> PathBuf {
    crate::store::Store::settings_dir().join("pomodoro.json")
}

/// Focus blocks finished today, from the settings folder; another day starts at zero.
fn load_done() -> (String, u32) {
    let day = today();
    let saved: Saved = std::fs::read(saved_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if saved.day == day {
        (day, saved.done)
    } else {
        (day, 0)
    }
}

fn save_done(day: &str, done: u32) {
    let root = crate::store::Store::settings_dir();
    let _ = std::fs::create_dir_all(&root);
    if let Ok(b) = serde_json::to_vec(&Saved {
        day: day.to_string(),
        done,
    }) {
        let _ = std::fs::write(saved_path(), b);
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    let m = STATE.get_or_init(|| {
        let (day, done) = load_done();
        Mutex::new(State::new(plan_now(), day, done))
    });
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The timer as the page draws it.
pub fn snapshot() -> Snapshot {
    state().snapshot(now_ms())
}

/// Start or pause.
pub fn toggle(cx: &mut App) {
    let now = now_ms();
    {
        let mut s = state();
        if s.running {
            s.pause(now);
        } else {
            s.start(now);
        }
    }
    refresh(cx);
}

/// Back to the start of a focus block, stopped.
pub fn reset(cx: &mut App) {
    state().reset();
    refresh(cx);
}

/// End this block now; a skipped focus block is not counted.
pub fn skip(cx: &mut App) {
    let (_, saved) = state().skip(now_ms());
    save_if(&saved);
    refresh(cx);
}

/// Preferences changed: lengths take effect, the whole phase when it is at rest.
pub fn replan() {
    state().change_plan(plan_now());
}

fn save_if(saved: &Option<(String, u32)>) {
    if let Some((day, done)) = saved {
        save_done(day, *done);
    }
}

fn refresh(cx: &mut App) {
    for handle in cx.windows() {
        if let Some(handle) = handle.downcast::<Workspace>() {
            let _ = handle.update(cx, |_, _, cx| cx.notify());
        }
    }
}

/// How a remaining time reads: `25:00`, and `00:00` at the end. Whole seconds left are rounded
/// up, so a fresh block shows its full minute for the first second.
pub fn clock(left_ms: i64) -> String {
    let secs = (left_ms.max(0) + 999) / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn finished_words(f: Finished, after: &Snapshot) -> (&'static str, String) {
    match f {
        Finished::Focus => (
            tr("专注结束", "Focus block finished"),
            crate::localized_format!(
                "休息 {} 分钟。",
                "Take a {}-minute break.",
                after.plan.minutes(after.phase)
            ),
        ),
        Finished::Short | Finished::Long => (
            tr("休息结束", "Break is over"),
            tr(
                "准备好就开始下一个番茄钟。",
                "Start the next focus block when you are ready.",
            )
            .to_string(),
        ),
    }
}

/// One loop for the whole app, started with the first window (see `app.rs`, beside reminders).
pub fn start(cx: &mut App) {
    cx.spawn(async |cx: &mut AsyncApp| {
        loop {
            let running = snapshot().running;
            cx.background_executor()
                .timer(Duration::from_millis(if running { 250 } else { 1000 }))
                .await;
            cx.update(|cx| {
                let now = now_ms();
                let (ticked, saved) = state().tick(now);
                save_if(&saved);
                match ticked {
                    Ticked::Idle | Ticked::Same => {}
                    Ticked::Second => refresh(cx),
                    Ticked::Finished(f) => {
                        refresh(cx);
                        let after = snapshot();
                        let (title, body) = finished_words(f, &after);
                        crate::app::notify_system(title, &body, cx);
                    }
                }
            });
        }
    })
    .detach();
}

/// The sidebar's always-there timer: shown while a session is under way (running, paused part
/// way, or between rounds), so the countdown stays in view in every view and page. The time
/// opens the Pomodoro page; the round button plays/pauses; 跳过 skips. `None` while idle keeps
/// the sidebar quiet until the timer is used.
pub(crate) fn chip(cx: &mut Context<crate::app::Workspace>) -> Option<AnyElement> {
    let s = snapshot();
    if !(s.running || s.left_ms < s.total_ms || s.round > 0) {
        return None;
    }
    let accent = match s.phase {
        Phase::Focus => Theme::primary(),
        Phase::Short => crate::design::color::warning(),
        Phase::Long => Theme::primary_500(),
    };
    let icon = if s.running {
        "pause-filled"
    } else {
        "play-filled"
    };
    let left = s.left_ms.clamp(0, s.total_ms.max(1));
    let progress = 1. - left as f32 / s.total_ms.max(1) as f32;
    let face = div()
        .id("pomodoro-chip-open")
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .cursor_pointer()
        .on_click(cx.listener(|w, _, _, cx| {
            w.show_view(crate::app::View::Pomodoro, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_none().size(px(7.)).rounded(px(4.)).bg(accent))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(Theme::text_caption())
                        .child(s.phase.label()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(clock(s.left_ms)),
                )
                .when(s.rounds > 1, |d| {
                    d.child(
                        div()
                            .text_size(px(10.))
                            .text_color(Theme::text_caption())
                            .child(format!("{}/{}", s.round, s.rounds)),
                    )
                }),
        )
        .children(crate::devtools::anchor_probe("pomodoro-chip-open"));
    let toggle = div()
        .id("pomodoro-chip-toggle")
        .relative()
        .flex_none()
        .size(px(26.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(accent)
        .hover(|s| s.opacity(0.88))
        .on_click(cx.listener(|_, _, _, cx| {
            toggle(cx);
            cx.notify();
        }))
        .child(crate::design::icon(icon, 13., Theme::bg_body()))
        .children(crate::devtools::anchor_probe("pomodoro-chip-toggle"));
    let skip = div()
        .id("pomodoro-chip-skip")
        .relative()
        .flex_none()
        .h(px(24.))
        .px(px(6.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(10.5))
        .text_color(Theme::text_caption())
        .bg(Theme::bg_overlay())
        .hover(|s| s.text_color(Theme::text()))
        .on_click(cx.listener(|_, _, _, cx| {
            skip(cx);
            cx.notify();
        }))
        .child(tr("跳过", "Skip"))
        .children(crate::devtools::anchor_probe("pomodoro-chip-skip"));
    Some(
        div()
            .id("pomodoro-chip")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(7.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(11.))
            .border_1()
            .border_color(Theme::line_border())
            .bg(Theme::bg_body())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(face)
                    .child(toggle)
                    .child(skip),
            )
            .child(Progress::new(progress).w_full())
            .into_any_element(),
    )
}

impl Workspace {
    /// 番茄钟: the countdown, its controls and the lengths, one centered column.
    pub(crate) fn render_pomodoro(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let s = snapshot();
        let left = s.left_ms.clamp(0, s.total_ms.max(1));
        let progress = 1. - left as f32 / s.total_ms.max(1) as f32;
        let time = clock(s.left_ms);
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
                        .child(tr("番茄钟", "Pomodoro")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Theme::text_caption())
                        .child(crate::localized_format!(
                            "今天完成 {} 个",
                            "{} done today",
                            s.done_today
                        )),
                ),
        );

        // The timer card: phase, the time, how far the block has come, the cycle and the buttons.
        let mut digits = div().flex().items_center().justify_center();
        for (i, c) in time.chars().enumerate() {
            let colon = c == ':';
            digits = digits.child(
                div()
                    .id(("pomodoro-digit", i))
                    .w(px(if colon { 24. } else { 42. }))
                    .flex()
                    .justify_center()
                    .text_size(px(64.))
                    .line_height(px(72.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if colon {
                        Theme::text_caption()
                    } else {
                        Theme::text()
                    })
                    .child(c.to_string()),
            );
        }

        let mut dots = div().flex().items_center().gap(px(6.));
        for i in 0..s.rounds {
            let done = i < s.round || s.phase == Phase::Long;
            dots = dots.child(
                div()
                    .size(px(8.))
                    .rounded(px(4.))
                    .when(done, |d| d.bg(Theme::primary()))
                    .when(!done, |d| d.border_1().border_color(Theme::line_border())),
            );
        }

        let start_label = if s.running {
            tr("暂停", "Pause")
        } else {
            tr("开始", "Start")
        };
        let controls = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .child(
                        Button::primary("pomodoro-toggle")
                            .icon(if s.running {
                                "pause-filled"
                            } else {
                                "play-filled"
                            })
                            .label(start_label)
                            .on_click(cx.listener(|_, _, _, cx| {
                                toggle(cx);
                                cx.notify();
                            })),
                    )
                    .children(crate::devtools::anchor_probe("pomodoro-toggle")),
            )
            .child(
                div()
                    .relative()
                    .child(
                        Button::outline("pomodoro-skip")
                            .label(tr("跳过", "Skip"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                skip(cx);
                                cx.notify();
                            })),
                    )
                    .children(crate::devtools::anchor_probe("pomodoro-skip")),
            )
            .child(
                div()
                    .relative()
                    .child(
                        Button::ghost("pomodoro-reset")
                            .label(tr("重置", "Reset"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                reset(cx);
                                cx.notify();
                            })),
                    )
                    .children(crate::devtools::anchor_probe("pomodoro-reset")),
            );

        let timer_card = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.))
            .py(px(26.))
            .px(px(16.))
            .rounded(px(crate::design::R))
            .border_1()
            .border_color(Theme::line_border())
            .bg(Theme::bg_overlay())
            .child(
                div()
                    .px(px(10.))
                    .py(px(2.))
                    .rounded(px(999.))
                    .bg(Theme::primary_fill_1())
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Theme::primary())
                    .child(s.phase.label()),
            )
            .child(digits)
            .child(Progress::new(progress).w(px(260.)))
            .child(dots)
            .child(controls);

        // The lengths: the same rows as Settings, right under the timer so a change shows at once.
        let f_sel = FOCUS_MIN
            .iter()
            .position(|&v| v == s.plan.focus)
            .unwrap_or(1);
        let s_sel = SHORT_MIN
            .iter()
            .position(|&v| v == s.plan.short)
            .unwrap_or(1);
        let l_sel = LONG_MIN.iter().position(|&v| v == s.plan.long).unwrap_or(1);
        let r_sel = ROUNDS.iter().position(|&v| v == s.plan.rounds).unwrap_or(2);
        let mins_label = |v: u32| -> String { crate::localized_format!("{} 分钟", "{} min", v) };
        let lengths = settings::group(
            "group-pomodoro",
            Some(tr("时长", "Lengths")),
            vec![
                settings::row(
                    tr("专注时长", "Focus length"),
                    Some(mins_label(s.plan.focus).into()),
                    settings::segmented(
                        "pomo-focus",
                        &["15", "25", "45", "60"],
                        f_sel,
                        |w, i, cx| w.set_pref(|p| p.pomodoro_focus = FOCUS_MIN[i], cx),
                        cx,
                    ),
                )
                .into_any_element(),
                settings::row(
                    tr("短休息", "Short break"),
                    Some(mins_label(s.plan.short).into()),
                    settings::segmented(
                        "pomo-short",
                        &["3", "5", "10", "15"],
                        s_sel,
                        |w, i, cx| w.set_pref(|p| p.pomodoro_short = SHORT_MIN[i], cx),
                        cx,
                    ),
                )
                .into_any_element(),
                settings::row(
                    tr("长休息", "Long break"),
                    Some(mins_label(s.plan.long).into()),
                    settings::segmented(
                        "pomo-long",
                        &["10", "15", "20", "30"],
                        l_sel,
                        |w, i, cx| w.set_pref(|p| p.pomodoro_long = LONG_MIN[i], cx),
                        cx,
                    ),
                )
                .into_any_element(),
                settings::row(
                    tr("几个番茄后长休息", "Long break after"),
                    None,
                    settings::segmented(
                        "pomo-rounds",
                        &["2", "3", "4", "6"],
                        r_sel,
                        |w, i, cx| w.set_pref(|p| p.pomodoro_rounds = ROUNDS[i], cx),
                        cx,
                    ),
                )
                .into_any_element(),
            ],
        );

        let column = div()
            .w_full()
            .max_w(px(520.))
            .flex()
            .flex_col()
            .gap(px(crate::design::geo().section_gap))
            .child(timer_card)
            .child(lengths);
        let body = div()
            .id("pomodoro-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .px(px(16.))
                    .pt(px(20.))
                    .pb(px(24.))
                    .child(column),
            );
        page.child(body).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            focus: 25,
            short: 5,
            long: 15,
            rounds: 4,
        }
    }

    #[core::prelude::v1::test]
    fn a_fresh_timer_waits_at_the_full_focus_block() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        assert_eq!(s.snapshot(0).left_ms, 25 * 60_000);
        assert!(!s.running);
        assert_eq!(clock(s.snapshot(0).left_ms), "25:00");
        assert_eq!(s.tick(1000).0, Ticked::Idle);
    }

    #[core::prelude::v1::test]
    fn pause_keeps_the_time_left_and_resume_continues_from_there() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        s.start(1_000);
        assert_eq!(s.tick(2_000).0, Ticked::Second);
        assert_eq!(s.snapshot(2_000).left_ms, 25 * 60_000 - 1_000);
        s.pause(2_000);
        assert_eq!(s.snapshot(60_000).left_ms, 25 * 60_000 - 1_000);
        assert_eq!(s.tick(61_000).0, Ticked::Idle);
        s.start(61_000);
        assert_eq!(s.snapshot(62_000).left_ms, 25 * 60_000 - 2_000);
    }

    #[core::prelude::v1::test]
    fn the_clock_rounds_up_and_ends_at_zero() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(1), "00:01");
        assert_eq!(clock(1_000), "00:01");
        assert_eq!(clock(1_001), "00:02");
        assert_eq!(clock(25 * 60_000), "25:00");
        assert_eq!(clock(61_000), "01:01");
    }

    #[core::prelude::v1::test]
    fn a_finished_focus_block_counts_once_and_starts_the_short_break() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        let now = 1_000;
        s.start(now);
        let end = now + 25 * 60_000;
        let (ticked, saved) = s.tick(end);
        assert_eq!(ticked, Ticked::Finished(Finished::Focus));
        let snap = s.snapshot(end);
        assert_eq!(snap.done_today, 1);
        assert_eq!(snap.round, 1);
        assert_eq!(snap.phase, Phase::Short);
        assert!(snap.running, "the break starts by itself");
        assert_eq!(snap.left_ms, 5 * 60_000);
        // Saved is what the day owes the file: one block.
        let saved = saved.unwrap();
        assert_eq!(saved.1, 1);
        // A tick right after does not count it twice.
        assert_eq!(s.tick(end + 500).0, Ticked::Second);
        assert_eq!(s.snapshot(end + 500).done_today, 1);
    }

    #[core::prelude::v1::test]
    fn the_fourth_focus_leads_to_the_long_break_and_resets_the_cycle() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        let mut now = 0;
        for i in 1..=4u32 {
            s.start(now);
            now += 25 * 60_000;
            let (ticked, _) = s.tick(now);
            assert_eq!(ticked, Ticked::Finished(Finished::Focus));
            let snap = s.snapshot(now);
            assert_eq!(snap.round, i);
            if i < 4 {
                assert_eq!(snap.phase, Phase::Short);
                now += 5 * 60_000;
                let (ticked, _) = s.tick(now);
                assert_eq!(ticked, Ticked::Finished(Finished::Short));
            } else {
                assert_eq!(snap.phase, Phase::Long);
            }
        }
        let snap = s.snapshot(now);
        assert_eq!(snap.phase, Phase::Long);
        assert_eq!(snap.left_ms, 15 * 60_000);
        assert_eq!(snap.done_today, 4);
        now += 15 * 60_000;
        let (ticked, saved) = s.tick(now);
        assert_eq!(ticked, Ticked::Finished(Finished::Long));
        assert!(saved.is_none());
        let snap = s.snapshot(now);
        assert_eq!(snap.phase, Phase::Focus);
        assert_eq!(snap.round, 0);
        assert!(!snap.running, "the next focus block waits for Start");
        assert_eq!(snap.left_ms, 25 * 60_000);
    }

    #[core::prelude::v1::test]
    fn skipping_a_focus_block_does_not_count_it() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        s.start(0);
        s.skip(1_000);
        let snap = s.snapshot(1_000);
        assert_eq!(snap.phase, Phase::Short);
        assert_eq!(snap.done_today, 0);
        assert_eq!(snap.round, 0);
        assert!(snap.running);
    }

    #[core::prelude::v1::test]
    fn a_new_length_applies_at_rest_and_leaves_a_paused_block_alone() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        let longer = Plan {
            focus: 45,
            ..plan()
        };
        s.change_plan(longer);
        assert_eq!(s.snapshot(0).left_ms, 45 * 60_000);
        // Part-way through, a new length keeps the time still to go.
        s.start(0);
        s.pause(10 * 60_000);
        let left = s.snapshot(10 * 60_000).left_ms;
        s.change_plan(plan());
        assert_eq!(s.snapshot(10 * 60_000).left_ms, left);
    }

    #[core::prelude::v1::test]
    fn reset_returns_to_a_stopped_full_focus_block() {
        let mut s = State::new(plan(), "2026-12-30".into(), 0);
        s.start(0);
        s.pause(5 * 60_000);
        s.reset();
        let snap = s.snapshot(0);
        assert_eq!(snap.phase, Phase::Focus);
        assert!(!snap.running);
        assert_eq!(snap.left_ms, 25 * 60_000);
    }
}
