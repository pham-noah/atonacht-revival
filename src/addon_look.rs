//! rustyfiles' `look.json` (docs/addons.md in gelenmedya/rustyfiles, "the look: look.json"):
//! the theme and the colours it resolved to, the accent, the interface font and its size, the
//! window material (HyperGlass with its five values) and the language. rustyfiles writes it
//! beside the add-ons' folders and rewrites it on every change; since 2026-12-24 an add-on in
//! its list follows it from its next update.
//!
//! Where it is: the path in `RUSTYFILES_LOOK` when rustyfiles started the program, else
//! `look.json` two folders above the program's folder (`<add-ons folder>\<id>\<version>\` ->
//! `<add-ons folder>`). Without it the add-on keeps its own settings, and `--theme` /
//! `--lang` are the only look rustyfiles' launcher passes on their own.
//!
//! The language is read and applied to the interface (English and Korean; unsupported
//! languages fall back to English, as the list's rule allows).
//!
//! A file that is missing, half written or not JSON leaves the app as it was: the last look
//! that worked stays on screen, and a look that is taken away returns the app to its settings.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use gpui::{Hsla, Rgba};

/// The file's layout; a new field does not change it, a changed meaning does.
#[allow(dead_code)]
pub const VERSION: u32 = 1;

/// Windows 11 22H2 is the first build with Mica and Mica Alt as system backdrops
/// (`DWMWA_SYSTEMBACKDROP_TYPE`); before it those materials are solid, as in rustyfiles.
pub const MATERIALS_BUILD: u32 = 22621;

/// rustyfiles' HyperGlass look defaults (the `rf-glass` shipped look), for a file that names
/// `glass` without the numbers.
const HG_DEFAULT: [f32; 4] = [52., 50., 67., 62.];

/// The `glass` block: frost, tint, refraction and saturation move the glass itself (0..100);
/// surface is the strength of the add-on's own wash over the glass (0..100), the alpha of the
/// window and content colours once the glass is up, as rustyfiles' `glass_washes` lays them.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct GlassValues {
    #[serde(default)]
    pub frost: Option<f32>,
    #[serde(default)]
    pub tint: Option<f32>,
    #[serde(default)]
    pub refraction: Option<f32>,
    #[serde(default)]
    pub saturation: Option<f32>,
    #[serde(default)]
    pub surface: Option<f32>,
}

/// The palette rustyfiles draws with, `#RRGGBB` or `#RRGGBBAA`. Alpha is kept: the window,
/// sidebar and content colours are meant to lie over the window material.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct LookColors {
    #[serde(default)]
    pub window: Option<String>,
    #[serde(default)]
    pub sidebar: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_secondary: Option<String>,
    #[serde(default)]
    pub text_tertiary: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default)]
    pub divider: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub accent_text: Option<String>,
    #[serde(default)]
    pub hover: Option<String>,
    #[serde(default)]
    pub pressed: Option<String>,
    #[serde(default)]
    pub selection: Option<String>,
    #[serde(default)]
    pub danger: Option<String>,
}

/// The whole file. Unknown fields are ignored; a field of the wrong type fails the parse and
/// the file is left alone (a broken file must not take the app down).
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct LookFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub theme_setting: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub font: Option<String>,
    #[serde(default)]
    pub text_percent: Option<u16>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub glass: Option<GlassValues>,
    #[serde(default)]
    pub colors: Option<LookColors>,
}

/// The window material rustyfiles is really drawing, as the file names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Material {
    #[default]
    Solid,
    Mica,
    MicaAlt,
    Acrylic,
    Glass,
}

/// The parsed palette: each colour that the file named, as it is drawn (no dark-mode mirror).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Palette {
    pub window: Option<Hsla>,
    pub sidebar: Option<Hsla>,
    pub content: Option<Hsla>,
    pub card: Option<Hsla>,
    pub text: Option<Hsla>,
    pub text_secondary: Option<Hsla>,
    pub text_tertiary: Option<Hsla>,
    pub border: Option<Hsla>,
    pub divider: Option<Hsla>,
    pub accent: Option<Hsla>,
    pub accent_text: Option<Hsla>,
    pub hover: Option<Hsla>,
    pub pressed: Option<Hsla>,
    pub selection: Option<Hsla>,
    pub danger: Option<Hsla>,
}

/// What the app draws with for one look file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolved {
    pub dark: bool,
    /// rustyfiles' Black theme: dark, opaque, no material.
    pub black: bool,
    pub accent: Option<Hsla>,
    pub accent_text: Option<Hsla>,
    pub palette: Palette,
    pub font: Option<&'static str>,
    pub text_percent: Option<u16>,
    /// The `glass.surface` the launcher wrote (0..100), for the wash over HyperGlass.
    pub surface: f32,
    pub material: Material,
    /// frost, tint, refraction, saturation while the material is Glass.
    pub glass: Option<[f32; 4]>,
    /// Interface language requested by `look.json` (e.g. `"ko"`, `"ko-KR"`, `"en"`, `"system"`).
    pub language: Option<String>,
}

/// `#RRGGBB` or `#RRGGBBAA`, the way `addon_look::hex` writes a colour into the file. Pure.
pub fn parse_hex(text: &str) -> Option<Hsla> {
    let t = text.trim();
    let hex = t.strip_prefix('#').unwrap_or(t);
    let bytes = |s: &str| u32::from_str_radix(s, 16).ok();
    match hex.len() {
        6 => Some(gpui::rgb(bytes(hex)?).into()),
        8 => {
            let rgb = bytes(&hex[..6])?;
            let a = u8::from_str_radix(&hex[6..], 16).ok()?;
            let mut h: Hsla = gpui::rgb(rgb).into();
            h.a = f32::from(a) / 255.;
            Some(h)
        }
        _ => None,
    }
}

/// 0xRRGGBB of a colour; its alpha is dropped.
#[cfg(test)]
pub fn rgb_hex(c: Hsla) -> u32 {
    let c: Rgba = c.into();
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    (byte(c.r) << 16) | (byte(c.g) << 8) | byte(c.b)
}

/// Composites `over` on an opaque `ground` (0xRRGGBB): what a solid window shows of a wash.
fn over_ground(over: Hsla, ground: u32) -> Hsla {
    let g: Rgba = gpui::rgb(ground);
    let o: Rgba = over.into();
    let a = o.a.clamp(0., 1.);
    let mix = |x: f32, y: f32| x * (1. - a) + y * a;
    let mut out: Hsla = Rgba {
        r: mix(g.r, o.r),
        g: mix(g.g, o.g),
        b: mix(g.b, o.b),
        a: 1.,
    }
    .into();
    out.a = 1.;
    out
}

/// The opaque ground under a window: black, the dark theme's or the light one's. Pure.
pub fn ground(black: bool, dark: bool) -> u32 {
    if black {
        0x000000
    } else if dark {
        0x202020
    } else {
        0xF3F3F3
    }
}

/// Where `look.json` is: `RUSTYFILES_LOOK` when set, else two folders above the program's own
/// folder (the add-on's `<id>\<version>` sits two deep in the add-ons folder). Pure.
pub fn resolve_path(env: Option<&OsStr>, exe_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = env.filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let dir = exe_dir?;
    Some(dir.parent()?.parent()?.join("look.json"))
}

/// The material a file names on this Windows build. Mica and Mica Alt need build 22621;
/// without them they are solid, as rustyfiles resolves them for Windows 10. Pure.
pub fn material_for(name: &str, build: u32) -> Material {
    match name.trim().to_ascii_lowercase().as_str() {
        "glass" => Material::Glass,
        "acrylic" => Material::Acrylic,
        "mica" if build >= MATERIALS_BUILD => Material::Mica,
        "mica_alt" if build >= MATERIALS_BUILD => Material::MicaAlt,
        _ => Material::Solid,
    }
}

fn parse_palette(c: &LookColors) -> Palette {
    let p = |v: &Option<String>| v.as_deref().and_then(parse_hex);
    Palette {
        window: p(&c.window),
        sidebar: p(&c.sidebar),
        content: p(&c.content),
        card: p(&c.card),
        text: p(&c.text),
        text_secondary: p(&c.text_secondary),
        text_tertiary: p(&c.text_tertiary),
        border: p(&c.border),
        divider: p(&c.divider),
        accent: p(&c.accent),
        accent_text: p(&c.accent_text),
        hover: p(&c.hover),
        pressed: p(&c.pressed),
        selection: p(&c.selection),
        danger: p(&c.danger),
    }
}

/// The look for a parsed file. Pure. `build` is this Windows build number (0 elsewhere).
pub fn resolve(f: &LookFile, build: u32) -> Resolved {
    let theme = f
        .theme
        .as_deref()
        .unwrap_or("dark")
        .trim()
        .to_ascii_lowercase();
    let black = theme == "black";
    let dark = black || theme != "light";
    let palette = f.colors.as_ref().map(parse_palette).unwrap_or_default();
    let accent = f.accent.as_deref().and_then(parse_hex).or(palette.accent);
    let material = if black {
        Material::Solid
    } else {
        material_for(f.material.as_deref().unwrap_or("solid"), build)
    };
    let glass = (material == Material::Glass).then(|| {
        let g = f.glass.as_ref();
        let v = |x: Option<f32>, d: f32| x.map(|v| v.clamp(0., 100.)).unwrap_or(d);
        [
            v(g.and_then(|g| g.frost), HG_DEFAULT[0]),
            v(g.and_then(|g| g.tint), HG_DEFAULT[1]),
            v(g.and_then(|g| g.refraction), HG_DEFAULT[2]),
            v(g.and_then(|g| g.saturation), HG_DEFAULT[3]),
        ]
    });
    let surface = if material == Material::Glass {
        f.glass
            .as_ref()
            .and_then(|g| g.surface)
            .map(|v| v.clamp(0., 100.))
            .unwrap_or(50.)
    } else {
        50.
    };
    let font = f
        .font
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| -> &'static str { &*Box::leak(s.to_string().into_boxed_str()) });
    let language = f
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Resolved {
        dark,
        black,
        accent,
        accent_text: palette.accent_text,
        palette,
        font,
        text_percent: f.text_percent.map(|v| v.clamp(75, 150)),
        surface,
        material,
        glass,
        language,
    }
}

/// The look for `--theme`/`--lang` without a `look.json`: only the theme the launcher named.
/// `system` (or no theme) means the app keeps its own appearance, so this returns `None`
/// unless a theme was named. Pure.
pub fn resolve_args(theme: Option<&str>) -> Option<Resolved> {
    let t = theme.map(str::trim).map(str::to_ascii_lowercase)?;
    let (dark, black) = match t.as_str() {
        "light" => (false, false),
        "dark" => (true, false),
        "black" => (true, true),
        _ => return None,
    };
    Some(Resolved {
        dark,
        black,
        material: Material::Solid,
        ..Resolved::default()
    })
}

/// What the launcher passes on its command line: `--theme <system|light|dark|black>` and
/// `--lang <code>`. Everything else is ignored, as docs/addons.md asks ("Accept unknown
/// arguments quietly: a later rustyfiles may pass more"). Pure.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args {
    pub theme: Option<String>,
    pub lang: Option<String>,
    /// The arguments that were not an add-on flag or its value: what is left to open.
    pub rest: Vec<String>,
}

pub fn parse_args(args: &[String]) -> Args {
    let mut out = Args::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        let known = matches!(flag, "--theme" | "--lang");
        if known {
            let had_inline = inline.is_some();
            let value =
                inline.or_else(|| args.get(i + 1).filter(|n| !n.starts_with("--")).cloned());
            if !had_inline && value.is_some() {
                i += 1;
            }
            match flag {
                "--theme" => out.theme = value,
                _ => out.lang = value,
            }
        } else if !flag.starts_with("--") {
            out.rest.push(a.clone());
        }
        // Any other `--flag` is a later rustyfiles' own: accepted and ignored, its value (if
        // one follows) is not touched.
        i += 1;
    }
    out
}

// ---- the active look

static ON: AtomicBool = AtomicBool::new(false);
static ACTIVE: RwLock<Option<Arc<Resolved>>> = RwLock::new(None);
/// Interface language passed via `--lang <code>` when no `look.json` overrides it.
static CLI_LANG: RwLock<Option<String>> = RwLock::new(None);
/// rustyfiles started this process as an add-on (or it sits in the add-ons folder).
static ADDON: AtomicBool = AtomicBool::new(false);

fn set_active(r: Option<Resolved>) {
    let on = r.is_some();
    *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = r.map(Arc::new);
    ON.store(on, Ordering::Release);
}

pub fn active() -> Option<Arc<Resolved>> {
    ON.load(Ordering::Acquire)
        .then(|| ACTIVE.read().unwrap_or_else(|e| e.into_inner()).clone())
        .flatten()
}

/// Whether this process runs as a rustyfiles add-on (rustyfiles set `RUSTYFILES_LOOK`, or the
/// program sits in the add-ons folder shaped `<add-ons>\<id>\<version>`).
pub fn addon() -> bool {
    ADDON.load(Ordering::Acquire)
}

pub fn dark() -> Option<bool> {
    active().map(|a| a.dark)
}

pub fn accent() -> Option<Hsla> {
    active().and_then(|a| a.accent)
}

/// The accent at an opacity: selection washes, hover rings and the like.
pub fn accent_alpha(a: f32) -> Option<Hsla> {
    accent().map(|mut c| {
        c.a *= a;
        c
    })
}

/// The alpha of the window and content washes over HyperGlass for the `surface` strength
/// (0..100), as rustyfiles' `glass_washes`: 50 is the shipped veil (dark 0.18 / 0.22, light
/// 0.20 / 0.35), 0 is none, 100 the Mica-strength veil (dark 0.40 / 0.45, light 0.30 / 0.50).
/// Pure.
pub fn glass_washes(dark: bool, surface: f32) -> (f32, f32) {
    let ((w50, c50), (w100, c100)) = if dark {
        ((0.18, 0.22), (0.40, 0.45))
    } else {
        ((0.20, 0.35), (0.30, 0.50))
    };
    let v = surface.clamp(0., 100.);
    let lerp = |a: f32, b: f32, t: f32| a * (1. - t) + b * t;
    if v <= 50. {
        let t = v / 50.;
        (lerp(0., w50, t), lerp(0., c50, t))
    } else {
        let t = (v - 50.) / 50.;
        (lerp(w50, w100, t), lerp(c50, c100, t))
    }
}

fn shown_palette(a: &Resolved, glass_up: bool) -> Palette {
    let mut p = a.palette;
    if glass_up && a.material == Material::Glass {
        let (w, c) = glass_washes(a.dark, a.surface);
        if let Some(col) = p.window.as_mut() {
            col.a = w;
        }
        if let Some(col) = p.content.as_mut() {
            col.a = c;
        }
        if let Some(col) = p.sidebar.as_mut() {
            col.a = 0.;
        }
    }
    p
}

pub fn palette() -> Option<Palette> {
    active().map(|a| shown_palette(&a, crate::addon_glass::running()))
}

pub fn font() -> Option<&'static str> {
    active().and_then(|a| a.font)
}

pub fn text_percent() -> Option<f32> {
    active().and_then(|a| a.text_percent).map(f32::from)
}

pub fn material() -> Option<Material> {
    active().map(|a| a.material)
}

/// HyperGlass' four look numbers while the material is `glass`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn glass() -> Option<[f32; 4]> {
    active().and_then(|a| a.glass)
}

/// Interface language requested by `look.json`, or `--lang <code>` from the command line.
pub fn language() -> Option<String> {
    if let Some(lang) = active().and_then(|a| a.language.clone()) {
        return Some(lang);
    }
    CLI_LANG.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The opaque colour a solid window shows for the look's window wash.
pub fn solid_window(p: &Palette, black: bool, dark: bool) -> Option<Hsla> {
    let w = p.window.or(p.sidebar)?;
    Some(over_ground(w, ground(black, dark)))
}

// ---- reading and watching the file

fn here() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

fn build_number() -> u32 {
    #[cfg(target_os = "windows")]
    {
        crate::theme::windows_build().unwrap_or(0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

/// The look file this process follows and the last text it read.
pub struct Watch {
    path: Option<PathBuf>,
    text: Option<String>,
}

impl Watch {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path, text: None }
    }

    /// The first look, and remember what the file said.
    pub fn load(&mut self) -> Option<Resolved> {
        let path = self.path.clone()?;
        let text = std::fs::read_to_string(&path).ok()?;
        self.text = Some(text.clone());
        let file: LookFile = serde_json::from_str(&text).ok()?;
        Some(resolve(&file, build_number()))
    }

    /// Reads the file again. Returns the look only when the file's text changed since the last
    /// look (a rewrite with the same look is no change); `Ok(None)` when the file went away
    /// and the app must return to its own settings; `Err(())` when nothing changed.
    pub fn poll(&mut self) -> Option<Option<Resolved>> {
        let path = self.path.as_ref()?;
        let text = std::fs::read_to_string(path).ok();
        if text == self.text {
            return None;
        }
        self.text = text.clone();
        let resolved = text
            .as_deref()
            .and_then(|t| serde_json::from_str::<LookFile>(t).ok())
            .map(|f| resolve(&f, build_number()));
        // A broken file keeps the look that was already on screen.
        if resolved.is_none() && text.is_some() {
            return None;
        }
        Some(resolved)
    }
}

/// The launcher's arguments, read once.
pub fn args() -> Args {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    parse_args(&raw)
}

/// The watcher for the live loop, filled by `init`.
static WATCH: std::sync::Mutex<Option<Watch>> = std::sync::Mutex::new(None);

/// Read the launch language without applying the look or starting the watcher.
pub fn startup_language() -> Option<String> {
    let a = args();
    let env = std::env::var_os("RUSTYFILES_LOOK");
    let mut watch = Watch::new(resolve_path(env.as_deref(), here().as_deref()));
    watch.load().and_then(|look| look.language).or_else(|| {
        a.lang
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

/// Installs the look this process starts with: the file (`RUSTYFILES_LOOK` or two folders up),
/// else the `--theme` the launcher passed. A file found is kept watching (`start_watch`).
pub fn init() {
    let a = args();
    let cli_lang = a
        .lang
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    *CLI_LANG.write().unwrap_or_else(|e| e.into_inner()) = cli_lang;
    let env = std::env::var_os("RUSTYFILES_LOOK");
    let path = resolve_path(env.as_deref(), here().as_deref());
    let mut watch = Watch::new(path);
    if let Some(r) = watch.load() {
        ADDON.store(true, Ordering::Release);
        set_active(Some(r));
        *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(watch);
        return;
    }
    // The launcher's own flags: only when no look file is there. A program started by rustyfiles
    // (`RUSTYFILES_LOOK` set) is an add-on even before its file arrives.
    ADDON.store(env.is_some(), Ordering::Release);
    set_active(resolve_args(a.theme.as_deref()));
}

/// A rewritten or removed file: installs the new look (`Some(None)` = gone, back to settings).
pub fn apply_poll(changed: Option<Resolved>) {
    set_active(changed);
}

/// Drops the interface font from the active look (not installed on this computer): the
/// platform face stands in.
fn clear_font() {
    let mut guard = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    if let Some(arc) = guard.as_mut() {
        let mut r = (**arc).clone();
        r.font = None;
        *arc = Arc::new(r);
    }
}

/// The look's interface font: reads the installed families once and probes the family; one
/// that is not installed falls back to the platform face.
pub fn check_fonts(cx: &gpui::App) {
    let Some(f) = font() else { return };
    let _ = crate::fonts::families(cx);
    if crate::fonts::installed(f, cx) {
        crate::fonts::probe(f, cx);
    } else {
        clear_font();
    }
}

/// Watches `look.json` while the app runs: a rewrite (or a removal) is applied at once, and
/// the HyperGlass state of every window is polled. The file is small; a look three times a
/// second reads as live for a settings change.
pub fn start_watch(cx: &mut gpui::App) {
    let Some(mut watch) = WATCH.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let changed = watch.poll();
            cx.update(|cx| {
                if let Some(next) = changed {
                    apply_poll(next);
                    crate::settings::addon_look_changed(cx);
                }
                crate::addon_glass::tick(cx);
            });
        }
    })
    .detach();
}

/// `--uninstall` (docs/addons.md, rule 5): puts back what Atonacht changed outside its own
/// folder and its settings. That is its Start with Windows entry; its notes, settings and
/// sync sign-in are the user's and stay.
pub fn uninstall() -> i32 {
    match crate::autostart::set(false) {
        Ok(()) => {
            crate::logging::write("addon: --uninstall cleared the Start with Windows entry");
            0
        }
        Err(e) => {
            crate::logging::write(&format!("addon: --uninstall failed: {e}"));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"{
      "version": 1,
      "theme": "dark",
      "theme_setting": "system",
      "language": "tr",
      "accent": "#29F7FF",
      "font": "Segoe UI Variable Text",
      "text_percent": 112,
      "material": "glass",
      "glass": { "frost": 40, "tint": 60, "refraction": 70, "saturation": 80, "surface": 30 },
      "colors": {
        "window": "#20202066",
        "sidebar": "#00000000",
        "content": "#14141473",
        "card": "#2C2C2C",
        "text": "#FFFFFFF0",
        "text_secondary": "#FFFFFFB3",
        "text_tertiary": "#FFFFFF75",
        "border": "#FFFFFF14",
        "divider": "#FFFFFF12",
        "accent": "#29F7FF",
        "accent_text": "#000000E6",
        "hover": "#FFFFFF0F",
        "pressed": "#FFFFFF1A",
        "selection": "#FFFFFF16",
        "danger": "#FF99A4"
      }
    }"##;

    #[test]
    fn the_documented_file_parses_and_resolves() {
        let f: LookFile = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(f.version, 1);
        assert_eq!(f.language.as_deref(), Some("tr"));
        let r = resolve(&f, 26100);
        assert!(r.dark && !r.black);
        assert_eq!(r.material, Material::Glass);
        assert_eq!(r.glass, Some([40., 60., 70., 80.]));
        assert_eq!(r.surface, 30.);
        assert_eq!(r.accent, parse_hex("#29F7FF"));
        assert_eq!(r.accent_text, parse_hex("#000000E6"));
        assert_eq!(r.font, Some("Segoe UI Variable Text"));
        assert_eq!(r.text_percent, Some(112));
        assert_eq!(r.language.as_deref(), Some("tr"));
        assert_eq!(r.palette.card, parse_hex("#2C2C2C"));
        // alpha is kept on the washes
        assert!((r.palette.window.unwrap().a - 0x66 as f32 / 255.).abs() < 0.01);
    }

    #[test]
    fn hex_colours_take_an_optional_alpha_and_reject_junk() {
        assert_eq!(parse_hex("#FFFFFF"), Some(gpui::rgb(0xFFFFFF).into()));
        let half = parse_hex("#FFFFFF80").unwrap();
        assert!((half.a - 0x80 as f32 / 255.).abs() < 0.01);
        assert_eq!(parse_hex("nonsense"), None);
        assert_eq!(parse_hex("#12345"), None);
        let round = parse_hex("#29F7FF").unwrap();
        assert_eq!(rgb_hex(round), 0x29F7FF);
    }

    #[test]
    fn mica_is_solid_on_windows_10_and_kept_on_windows_11() {
        assert_eq!(material_for("mica", 19045), Material::Solid);
        assert_eq!(material_for("mica", 22621), Material::Mica);
        assert_eq!(material_for("mica_alt", 19045), Material::Solid);
        assert_eq!(material_for("mica_alt", 26100), Material::MicaAlt);
        assert_eq!(material_for("acrylic", 19045), Material::Acrylic);
        assert_eq!(material_for("glass", 19045), Material::Glass);
        assert_eq!(material_for("solid", 26100), Material::Solid);
        assert_eq!(material_for("whatever", 26100), Material::Solid);
    }

    #[test]
    fn glass_without_numbers_takes_the_shipped_look_and_other_materials_have_no_glass() {
        let f: LookFile = serde_json::from_str(r##"{"theme":"dark","material":"glass"}"##).unwrap();
        let r = resolve(&f, 26100);
        assert_eq!(r.glass, Some(HG_DEFAULT));
        assert_eq!(r.surface, 50.);
        let f: LookFile =
            serde_json::from_str(r##"{"theme":"dark","material":"acrylic","glass":{"frost":10}}"##)
                .unwrap();
        assert_eq!(resolve(&f, 26100).glass, None);
    }

    #[test]
    fn glass_washes_follow_the_surface_strength() {
        let near = |got: (f32, f32), want: (f32, f32)| {
            assert!(
                (got.0 - want.0).abs() < 1e-4 && (got.1 - want.1).abs() < 1e-4,
                "{got:?} != {want:?}"
            );
        };
        near(glass_washes(true, 50.), (0.18, 0.22));
        near(glass_washes(false, 50.), (0.20, 0.35));
        near(glass_washes(true, 0.), (0., 0.));
        near(glass_washes(false, 0.), (0., 0.));
        near(glass_washes(true, 100.), (0.40, 0.45));
        near(glass_washes(false, 100.), (0.30, 0.50));
        near(glass_washes(true, 25.), (0.09, 0.11));
        near(glass_washes(true, 150.), glass_washes(true, 100.));
    }

    #[test]
    fn the_glass_wash_replaces_the_file_alpha_only_while_glass_is_up() {
        let f: LookFile = serde_json::from_str(SAMPLE).unwrap();
        let r = resolve(&f, 26100);
        let up = shown_palette(&r, true);
        // surface 30: 60% of the dark 50 veil
        assert!((up.window.unwrap().a - 0.108).abs() < 1e-3);
        assert!((up.content.unwrap().a - 0.132).abs() < 1e-3);
        assert_eq!(up.sidebar.unwrap().a, 0.);
        let down = shown_palette(&r, false);
        assert_eq!(down.window, r.palette.window);
        assert_eq!(down.content, r.palette.content);
    }

    #[test]
    fn the_black_theme_is_dark_and_opaque_whatever_the_material() {
        let f: LookFile = serde_json::from_str(
            r##"{"theme":"black","material":"glass","colors":{"window":"#202020"}}"##,
        )
        .unwrap();
        let r = resolve(&f, 26100);
        assert!(r.dark && r.black);
        assert_eq!(r.material, Material::Solid);
        assert_eq!(r.glass, None);
        let solid = solid_window(&r.palette, r.black, r.dark).unwrap();
        assert_eq!(solid.a, 1.);
    }

    #[test]
    fn a_solid_material_composites_the_window_wash_on_its_ground() {
        let f: LookFile = serde_json::from_str(
            r##"{"theme":"dark","material":"solid","colors":{"window":"#20202066"}}"##,
        )
        .unwrap();
        let r = resolve(&f, 26100);
        let w = solid_window(&r.palette, r.black, r.dark).unwrap();
        assert_eq!(w.a, 1.);
        // #202020 over the #202020 ground stays #202020
        assert_eq!(rgb_hex(w), 0x202020);
    }

    #[test]
    fn the_path_comes_from_the_environment_or_two_folders_up() {
        let env = resolve_path(
            Some(OsStr::new(r"C:\x\look.json")),
            Some(Path::new(r"C:\addons\atonacht\0.2.0")),
        );
        assert_eq!(env.unwrap(), PathBuf::from(r"C:\x\look.json"));
        let exe = Path::new(r"C:\addons\atonacht\0.2.0");
        assert_eq!(
            resolve_path(None, Some(exe)).unwrap(),
            PathBuf::from(r"C:\addons\look.json")
        );
        assert_eq!(resolve_path(None, None), None);
    }

    #[test]
    fn the_launcher_arguments_take_their_values_and_leave_files_alone() {
        let a = parse_args(&[
            "--theme".into(),
            "dark".into(),
            "--lang".into(),
            "tr".into(),
            "--future-flag".into(),
            "x".into(),
            r"C:\notes\note.md".into(),
        ]);
        assert_eq!(a.theme.as_deref(), Some("dark"));
        assert_eq!(a.lang.as_deref(), Some("tr"));
        // an unknown flag is dropped; its value is not a flag, so it is left as a positional
        assert_eq!(
            a.rest,
            vec!["x".to_string(), r"C:\notes\note.md".to_string()]
        );
        let b = parse_args(&["--theme=light".into(), "--lang=en".into()]);
        assert_eq!(b.theme.as_deref(), Some("light"));
        assert_eq!(b.lang.as_deref(), Some("en"));
        assert!(b.rest.is_empty());
    }

    #[test]
    fn theme_arguments_name_a_theme_or_keep_the_settings() {
        assert!(!resolve_args(Some("light")).unwrap().dark);
        let dark = resolve_args(Some("dark")).unwrap();
        assert!(dark.dark && !dark.black);
        let black = resolve_args(Some("black")).unwrap();
        assert!(black.dark && black.black && black.material == Material::Solid);
        assert_eq!(resolve_args(Some("system")), None);
        assert_eq!(resolve_args(None), None);
    }

    /// The look installs into the theme tokens the UI draws with. Takes the process-wide look,
    /// so it is kept out of the parallel run: `cargo test -p atonacht --bin atonacht addon_look
    /// -- --ignored --test-threads=1`.
    #[test]
    #[ignore = "takes the global look; run with --ignored --test-threads=1"]
    fn the_look_reaches_the_theme_tokens() {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                apply_poll(None);
            }
        }
        let _reset = Reset;
        let f: LookFile = serde_json::from_str(SAMPLE).unwrap();
        let r = resolve(&f, 26100);
        apply_poll(Some(r.clone()));
        use crate::theme::Theme;
        assert_eq!(Theme::primary(), r.accent.unwrap());
        assert_eq!(Theme::caret(), r.accent.unwrap());
        assert_eq!(Theme::selection(), r.palette.selection.unwrap());
        assert_eq!(Theme::bg_body(), r.palette.card.unwrap());
        assert_eq!(Theme::text(), r.palette.text.unwrap());
        assert_eq!(Theme::line_border(), r.palette.border.unwrap());
        assert_eq!(Theme::menu_highlight(), r.accent.unwrap());
        assert_eq!(Theme::danger(), r.palette.danger.unwrap());
        assert_eq!(crate::design::color::foreground(), r.palette.text.unwrap());
        assert_eq!(crate::design::color::popover(), r.palette.card.unwrap());
        assert_eq!(crate::design::color::ring(), r.accent.unwrap());
        assert_eq!(crate::theme::ui_family(), "Segoe UI Variable Text");
        assert_eq!(crate::theme::ui_font(), 13. * 112. / 100.);
        // `settings::sync_dark` copies this into `theme::dark()` on the app's side.
        assert_eq!(crate::addon_look::dark(), Some(true));
        let mica = crate::theme::windows_build().unwrap_or(0) >= MATERIALS_BUILD;
        assert_eq!(
            crate::theme::window_background(),
            if mica {
                gpui::WindowBackgroundAppearance::MicaBackdrop
            } else {
                gpui::WindowBackgroundAppearance::Blurred
            }
        );
        // Every material maps to its backdrop, and Black is always dark and solid.
        let mut solid = f.clone();
        solid.material = Some("solid".into());
        apply_poll(Some(resolve(&solid, 26100)));
        assert_eq!(
            crate::theme::window_background(),
            gpui::WindowBackgroundAppearance::Opaque
        );
        assert_eq!(Theme::primary(), r.accent.unwrap());
        let mut black = f.clone();
        black.theme = Some("black".into());
        black.material = Some("mica".into());
        apply_poll(Some(resolve(&black, 26100)));
        assert_eq!(crate::addon_look::dark(), Some(true));
        assert!(crate::addon_look::active().unwrap().black);
        assert_eq!(
            crate::theme::window_background(),
            gpui::WindowBackgroundAppearance::Opaque
        );
        // A removed file goes back to the app's own settings and theme.
        apply_poll(None);
        assert!(crate::addon_look::active().is_none());
        assert_ne!(Theme::primary(), r.accent.unwrap());
    }

    #[test]
    fn a_rewrite_is_seen_and_a_removed_file_clears_the_look() {
        let dir = std::env::temp_dir().join(format!("atonacht-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("look.json");
        std::fs::write(&path, SAMPLE).unwrap();
        let mut w = Watch::new(Some(path.clone()));
        let first = w.load().unwrap();
        assert_eq!(first.accent, parse_hex("#29F7FF"));
        assert!(w.poll().is_none(), "same text is no change");
        std::fs::write(&path, SAMPLE.replace("#29F7FF", "#FF8800")).unwrap();
        let second = w.poll().unwrap().unwrap();
        assert_eq!(second.accent, parse_hex("#FF8800"));
        std::fs::write(&path, "{ not json").unwrap();
        assert!(w.poll().is_none(), "a broken file keeps the last look");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(w.poll(), Some(None), "a removed file goes back to settings");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn language_in_look_file_reloads_cleanly() {
        let dir = std::env::temp_dir().join(format!("atonacht-look-lang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("look.json");
        std::fs::write(&path, r#"{"version":1,"theme":"dark","language":"ko-KR"}"#).unwrap();
        let mut w = Watch::new(Some(path.clone()));
        let first = w.load().unwrap();
        assert_eq!(first.language.as_deref(), Some("ko-KR"));
        assert_eq!(
            crate::l10n::parse_locale(first.language.as_deref().unwrap()),
            Some(crate::settings::Lang::Ko)
        );
        std::fs::write(&path, r#"{"version":1,"theme":"dark","language":"en"}"#).unwrap();
        let second = w.poll().unwrap().unwrap();
        assert_eq!(second.language.as_deref(), Some("en"));
        assert_eq!(
            crate::l10n::parse_locale(second.language.as_deref().unwrap()),
            Some(crate::settings::Lang::En)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
