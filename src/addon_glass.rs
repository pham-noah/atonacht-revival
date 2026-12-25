//! HyperGlass for an add-on that follows `look.json`: when the file's `material` is `glass`,
//! the window is drawn with rustyfiles' glass (`rf-glass`, the standalone crate HyperTask and
//! RustyWallpaper use). The engine attaches to the window's HWND on its own thread; while it
//! starts the window stays on Acrylic, and once it reports `Running` the window turns
//! transparent so the glass shows through. A window the engine cannot draw on stays Acrylic,
//! as docs/addons.md says and as rustyfiles itself falls back.
//!
//! `tick` runs from the add-on watch loop: it attaches the glass of every open window, asks
//! the engine how it is doing, and detaches windows that closed.

#[cfg(target_os = "windows")]
mod windows_glass {
    use gpui::{App, Window, WindowBackgroundAppearance};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::addon_look::Material;

    static RUNNING: AtomicBool = AtomicBool::new(false);

    #[derive(Default)]
    struct Slot {
        attached: bool,
        /// The window background is Transparent (the glass is up and drawing).
        transparent: bool,
        dark: bool,
        /// The engine refused this window: it stays on Acrylic until the look changes.
        failed: bool,
    }

    static SLOTS: Mutex<Option<HashMap<isize, Slot>>> = Mutex::new(None);
    static LOOK: Mutex<Option<[f32; 4]>> = Mutex::new(None);

    fn hwnd_of(window: &Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    /// The backdrop a glass window shows until the engine has drawn: Mica on Windows 11,
    /// Acrylic where Mica does not exist (what a glass window opens with).
    fn waiting() -> WindowBackgroundAppearance {
        if crate::theme::windows_build().unwrap_or(0) >= crate::addon_look::MATERIALS_BUILD {
            WindowBackgroundAppearance::MicaBackdrop
        } else {
            WindowBackgroundAppearance::Blurred
        }
    }

    /// The glass values and dark flag while the look asks for HyperGlass.
    fn wanted() -> Option<([f32; 4], bool)> {
        if crate::addon_look::material() != Some(Material::Glass) {
            return None;
        }
        let hg = crate::addon_look::glass().unwrap_or([52., 50., 67., 62.]);
        let dark = crate::addon_look::dark().unwrap_or(false);
        Some((hg, dark))
    }

    fn set_look_if_changed(hg: [f32; 4]) {
        let mut last = LOOK.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(hg) {
            return;
        }
        *last = Some(hg);
        rf_glass::set_look(rf_glass::LookParams {
            frost: hg[0],
            tint: hg[1],
            refraction: hg[2],
            saturation: hg[3],
        });
    }

    fn apply(window: &mut Window, hwnd: isize, want: Option<([f32; 4], bool)>) {
        let mut guard = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        let Some((_, dark)) = want else {
            if let Some(slot) = map.remove(&hwnd)
                && slot.attached
            {
                rf_glass::detach(hwnd);
            }
            // "Transparent" turns on a window accent policy Mica does not turn off: clear it
            // first so the next material is clean (rustyfiles does the same).
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
            window.set_background_appearance(crate::theme::window_background());
            return;
        };
        let slot = map.entry(hwnd).or_default();
        if slot.failed {
            window.set_background_appearance(WindowBackgroundAppearance::Blurred);
            return;
        }
        if !slot.attached || slot.dark != dark {
            if slot.attached {
                rf_glass::detach(hwnd);
            }
            if rf_glass::attach(hwnd, dark) {
                rf_glass::set_freezable(hwnd, true);
                slot.attached = true;
                slot.dark = dark;
                slot.transparent = false;
            } else {
                rf_glass::detach(hwnd);
                slot.attached = false;
                slot.failed = true;
                crate::logging::write(&format!(
                    "addon: HyperGlass attach({hwnd:#x}, dark={dark}) failed; Acrylic stays"
                ));
                window.set_background_appearance(WindowBackgroundAppearance::Blurred);
                return;
            }
        }
        match rf_glass::state(hwnd) {
            rf_glass::GlassState::Running => {
                if !slot.transparent {
                    window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                    slot.transparent = true;
                    crate::logging::write(&format!("addon: HyperGlass running on {hwnd:#x}"));
                }
            }
            rf_glass::GlassState::Failed(why) => {
                rf_glass::detach(hwnd);
                slot.attached = false;
                slot.transparent = false;
                slot.failed = true;
                crate::logging::write(&format!(
                    "addon: HyperGlass failed on {hwnd:#x}: {why}; Acrylic stays"
                ));
                window.set_background_appearance(WindowBackgroundAppearance::Blurred);
            }
            _ => {
                // still starting: the window waits on Mica (Acrylic where Mica does not exist)
                if !slot.transparent {
                    window.set_background_appearance(waiting());
                }
            }
        }
    }

    /// One look at every open window: attach, poll, detach the windows that are gone.
    pub fn tick(cx: &mut App) {
        let want = wanted();
        if let Some((hg, _)) = want {
            set_look_if_changed(hg);
        }
        let windows: Vec<_> = cx
            .windows()
            .into_iter()
            .filter_map(|w| w.downcast::<crate::app::Workspace>())
            .collect();
        let mut live = Vec::new();
        for h in windows {
            let _ = h.update(cx, |_, window, _| {
                if let Some(hwnd) = hwnd_of(window) {
                    live.push(hwnd);
                    apply(window, hwnd, want);
                }
            });
        }
        let mut guard = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        let mut running = false;
        if let Some(map) = guard.as_mut() {
            map.retain(|hwnd, slot| {
                if live.contains(hwnd) {
                    true
                } else {
                    if slot.attached {
                        rf_glass::detach(*hwnd);
                    }
                    false
                }
            });
            running = map.values().any(|s| s.transparent);
        }
        drop(guard);
        if RUNNING.swap(running, Ordering::AcqRel) != running {
            cx.refresh_windows();
        }
    }

    // (the doc comment above is kept on the function in the re-export below)
    /// Whether the glass engine is up on any window.
    pub fn running() -> bool {
        RUNNING.load(Ordering::Acquire)
    }

    /// The look changed: drop the glass the old look attached and start again with the new one.
    pub fn on_look(cx: &mut App) {
        let old = SLOTS.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(map) = old {
            for (hwnd, slot) in map {
                if slot.attached {
                    rf_glass::detach(hwnd);
                }
            }
        }
        *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tick(cx);
    }
}

#[cfg(target_os = "windows")]
pub use windows_glass::{on_look, running, tick};

#[cfg(not(target_os = "windows"))]
pub fn tick(_cx: &mut gpui::App) {}

#[cfg(not(target_os = "windows"))]
pub fn on_look(_cx: &mut gpui::App) {}

#[cfg(not(target_os = "windows"))]
pub fn running() -> bool {
    false
}
