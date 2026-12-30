//! Page transitions: WinUI 3's slide and fade, the same constants as RustyFiles' `nav_anim.rs`.
//!
//! Numbers are RustyFiles': WinUI's decelerate curve cubic-bezier(0.1, 0.9, 0.2, 1),
//! horizontal 200 ms over 28 px for opening a note and for coming back out, vertical
//! 220 ms over 24 px for everything else (switching views, tabs, folders), and the
//! page is fully opaque after the first 45 % of the duration. Everything here is a
//! pure function; `Workspace::start_nav` in `app.rs` does the drawing and the gate.

use crate::app::View;

/// Which way a page arrives (the direction of travel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTransition {
    BottomToTop,
    TopToBottom,
    RightToLeft,
    LeftToRight,
}

impl NavTransition {
    /// Every transition, for the tests that walk them.
    #[cfg(test)]
    pub const ALL: [NavTransition; 4] = [
        NavTransition::BottomToTop,
        NavTransition::TopToBottom,
        NavTransition::RightToLeft,
        NavTransition::LeftToRight,
    ];

    pub const fn duration_ms(self) -> u64 {
        match self {
            NavTransition::BottomToTop | NavTransition::TopToBottom => 220,
            NavTransition::RightToLeft | NavTransition::LeftToRight => 200,
        }
    }

    #[cfg(test)]
    pub const fn is_horizontal(self) -> bool {
        matches!(
            self,
            NavTransition::RightToLeft | NavTransition::LeftToRight
        )
    }
}

/// Settings › Appearance › Page transitions: off, WinUI's contextual choice, or one fixed direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAnimPref {
    Off,
    Auto,
    BottomToTop,
    TopToBottom,
    RightToLeft,
    LeftToRight,
}

impl PageAnimPref {
    /// Stored in `preferences.json` as `page_transitions`: "", "auto", "btt", "ttb", "rtl", "ltr".
    pub const KEYS: [&'static str; 6] = ["", "auto", "btt", "ttb", "rtl", "ltr"];

    /// Position in the settings dropdown; also the value kept in `settings::PAGE_ANIM`.
    pub fn index(self) -> usize {
        match self {
            PageAnimPref::Off => 0,
            PageAnimPref::Auto => 1,
            PageAnimPref::BottomToTop => 2,
            PageAnimPref::TopToBottom => 3,
            PageAnimPref::RightToLeft => 4,
            PageAnimPref::LeftToRight => 5,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => PageAnimPref::Auto,
            2 => PageAnimPref::BottomToTop,
            3 => PageAnimPref::TopToBottom,
            4 => PageAnimPref::RightToLeft,
            5 => PageAnimPref::LeftToRight,
            _ => PageAnimPref::Off,
        }
    }

    pub fn parse(s: &str) -> Self {
        let s = s.trim();
        Self::from_index(Self::KEYS.iter().position(|k| *k == s).unwrap_or(0))
    }

    pub fn key(self) -> &'static str {
        Self::KEYS[self.index()]
    }

    /// The transition to play for a move; `None` is a hard cut. `Auto` takes the move's own
    /// direction; a fixed choice slides every page the same way.
    pub fn resolve(self, auto: Option<NavTransition>) -> Option<NavTransition> {
        match self {
            PageAnimPref::Off => None,
            PageAnimPref::Auto => auto,
            PageAnimPref::BottomToTop => Some(NavTransition::BottomToTop),
            PageAnimPref::TopToBottom => Some(NavTransition::TopToBottom),
            PageAnimPref::RightToLeft => Some(NavTransition::RightToLeft),
            PageAnimPref::LeftToRight => Some(NavTransition::LeftToRight),
        }
    }
}

/// Where the window is, for deciding which way a move goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Doc,
    Folder,
    Trash,
    Tasks,
    Calendar,
    Board,
    Pomodoro,
    Settings,
}

pub fn place_of(view: View) -> Place {
    match view {
        View::Doc => Place::Doc,
        View::Folder | View::Default => Place::Folder,
        View::Trash => Place::Trash,
        View::Tasks => Place::Tasks,
        View::Calendar => Place::Calendar,
        View::Board => Place::Board,
        View::Pomodoro => Place::Pomodoro,
        View::Settings => Place::Settings,
    }
}

/// RustyFiles' `classify_navigation`, grown to the page level: opening a note slips in
/// from the right, coming back out slips left, anything else rises from below.
pub fn classify(from: Place, to: Place) -> Option<NavTransition> {
    if from == to {
        return None;
    }
    match (from, to) {
        (Place::Folder, Place::Doc) => Some(NavTransition::RightToLeft),
        (Place::Doc, Place::Folder) => Some(NavTransition::LeftToRight),
        _ => Some(NavTransition::BottomToTop),
    }
}

pub fn classify_views(from: View, to: View) -> Option<NavTransition> {
    classify(place_of(from), place_of(to))
}

/// How far the page travels, in pixels, at the start of a horizontal move.
pub const SLIDE_X_PX: f32 = 28.;
/// How far the page travels, in pixels, at the start of a vertical move.
pub const SLIDE_Y_PX: f32 = 24.;
/// The page is fully opaque once this share of the duration has passed.
pub const FADE_PORTION: f32 = 0.45;

/// WinUI's decelerate curve cubic-bezier(0.1, 0.9, 0.2, 1): x solved for `t` by Newton,
/// y read off the same `u`. Same six iterations as RustyFiles.
pub fn winui_decelerate(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let (x1, y1, x2, y2) = (0.1, 0.9, 0.2, 1.0);
    // Cubic, quadratic and linear coefficients of the x curve; Horner's form throughout.
    let ax = 1. - 3. * x2 + 3. * x1;
    let bx = 3. * x2 - 6. * x1;
    let cx = 3. * x1;
    let mut u = t;
    for _ in 0..6 {
        let x = ((ax * u + bx) * u + cx) * u;
        let dx = (3. * ax * u + 2. * bx) * u + cx;
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - (x - t) / dx).clamp(0., 1.);
    }
    let ay = 1. - 3. * y2 + 3. * y1;
    let by = 3. * y2 - 6. * y1;
    let cy = 3. * y1;
    ((ay * u + by) * u + cy) * u
}

/// One frame of a transition at `t` in 0..=1: where the page sits and how opaque it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavFrame {
    pub dx: f32,
    pub dy: f32,
    pub opacity: f32,
}

pub fn frame(kind: NavTransition, t: f32) -> NavFrame {
    let t = t.clamp(0., 1.);
    let travel = 1. - winui_decelerate(t);
    // Positive dx moves the page right, positive dy moves it down: the page starts
    // off in the direction opposite to where it is going.
    let (dx, dy) = match kind {
        NavTransition::RightToLeft => (SLIDE_X_PX * travel, 0.),
        NavTransition::LeftToRight => (-SLIDE_X_PX * travel, 0.),
        NavTransition::BottomToTop => (0., SLIDE_Y_PX * travel),
        NavTransition::TopToBottom => (0., -SLIDE_Y_PX * travel),
    };
    let opacity = if t >= FADE_PORTION {
        1.
    } else {
        let f = 1. - t / FADE_PORTION;
        1. - f * f
    };
    NavFrame { dx, dy, opacity }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_ends_at_both_ends() {
        assert_eq!(winui_decelerate(0.), 0.);
        assert!((winui_decelerate(1.) - 1.).abs() < 1e-4);
        // Front-loaded: most of the distance is covered in the first quarter.
        assert!(winui_decelerate(0.25) > 0.8);
        assert!(winui_decelerate(0.5) > winui_decelerate(0.25));
    }

    #[test]
    fn a_page_starts_off_and_lands_flush() {
        let start = frame(NavTransition::RightToLeft, 0.);
        assert_eq!((start.dx, start.dy, start.opacity), (SLIDE_X_PX, 0., 0.));
        let start = frame(NavTransition::BottomToTop, 0.);
        assert_eq!((start.dx, start.dy, start.opacity), (0., SLIDE_Y_PX, 0.));
        for kind in NavTransition::ALL {
            let end = frame(kind, 1.);
            assert_eq!((end.dx, end.dy, end.opacity), (0., 0., 1.));
            let mid = frame(kind, FADE_PORTION);
            assert_eq!(mid.opacity, 1.);
            assert!(frame(kind, 0.1).opacity < 0.7);
        }
    }

    #[test]
    fn horizontal_moves_take_200ms_vertical_220() {
        assert_eq!(NavTransition::RightToLeft.duration_ms(), 200);
        assert_eq!(NavTransition::LeftToRight.duration_ms(), 200);
        assert_eq!(NavTransition::BottomToTop.duration_ms(), 220);
        assert_eq!(NavTransition::TopToBottom.duration_ms(), 220);
        assert!(NavTransition::LeftToRight.is_horizontal());
        assert!(!NavTransition::BottomToTop.is_horizontal());
    }

    #[test]
    fn opening_note_slides_in_and_back_slides_out() {
        assert_eq!(
            classify(Place::Folder, Place::Doc),
            Some(NavTransition::RightToLeft)
        );
        assert_eq!(
            classify(Place::Doc, Place::Folder),
            Some(NavTransition::LeftToRight)
        );
        assert_eq!(
            classify(Place::Tasks, Place::Calendar),
            Some(NavTransition::BottomToTop)
        );
        assert_eq!(classify(Place::Doc, Place::Doc), None);
        assert_eq!(
            classify_views(View::Folder, View::Doc),
            Some(NavTransition::RightToLeft)
        );
    }

    #[test]
    fn the_pref_resolves_and_round_trips_its_key() {
        assert_eq!(
            PageAnimPref::parse("auto").resolve(Some(NavTransition::RightToLeft)),
            Some(NavTransition::RightToLeft)
        );
        assert_eq!(
            PageAnimPref::parse("rtl").resolve(Some(NavTransition::BottomToTop)),
            Some(NavTransition::RightToLeft)
        );
        assert_eq!(
            PageAnimPref::parse("").resolve(Some(NavTransition::BottomToTop)),
            None
        );
        assert_eq!(PageAnimPref::parse("nonsense"), PageAnimPref::Off);
        for pref in [
            PageAnimPref::Off,
            PageAnimPref::Auto,
            PageAnimPref::BottomToTop,
            PageAnimPref::TopToBottom,
            PageAnimPref::RightToLeft,
            PageAnimPref::LeftToRight,
        ] {
            assert_eq!(PageAnimPref::parse(pref.key()), pref);
            assert_eq!(PageAnimPref::from_index(pref.index()), pref);
        }
    }
}
