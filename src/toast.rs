//! A Windows notification that actually shows: the classic tray balloon.
//!
//! A WinRT toast needs a notifier id an unpackaged app does not have — Windows accepts the call
//! and drops the toast — so a reminder would be silent. The tray balloon needs no registration:
//! a hidden window, an icon in the notification area for the few seconds it takes to show, the
//! balloon, then the icon goes. Text is cut to what the balloon's fixed buffers hold (64 and 256
//! wide characters) rather than failing.
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, HICON, IDI_APPLICATION,
    LoadIconW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE,
    WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::PCWSTR;

/// What the user clicked, waiting to be opened: the note id of the balloon they hit.
static CLICKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// The note a balloon is offering, for the window procedure to hand back on a click.
static OFFERED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Post `title` and `body` on a thread of its own (a reminder must not wait on the notification),
/// offering `note`: clicking the balloon opens it.
pub fn post_note(title: &str, body: &str, note: Option<String>) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || show(&title, &body, note));
}

/// The note of the balloon the user has clicked since the last call, if any.
pub fn take_clicked() -> Option<String> {
    CLICKED.lock().ok()?.pop()
}

fn wide(s: &str, cap: usize) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().take(cap.saturating_sub(1)).collect();
    v.push(0);
    v
}

/// NIN_BALLOONUSERCLICK: the user clicked the balloon rather than letting it fade.
const WM_BALLOON_CLICK: u32 = 0x0400 + 5;

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_BALLOON_CLICK {
        // The click is worth nothing without the note, and the thread that owns it is asleep.
        if let Some(note) = OFFERED.lock().ok().and_then(|mut o| o.take())
            && let Ok(mut q) = CLICKED.lock()
        {
            q.push(note)
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

pub(crate) fn show(title: &str, body: &str, note: Option<String>) -> Result<(), String> {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return Ok(());
        };
        let class = wide("AtonachtNotify", 64);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            PCWSTR(class.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            return Ok(());
        };
        if let Ok(mut o) = OFFERED.lock() {
            *o = note
        }
        let icon: HICON = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        nid.uFlags = NIF_ICON | NIF_TIP | NIF_INFO;
        nid.hIcon = icon;
        let tip = wide("Atonacht", 128);
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        let t = wide(title, 64);
        nid.szInfoTitle[..t.len()].copy_from_slice(&t);
        let b = wide(body, 256);
        nid.szInfo[..b.len()].copy_from_slice(&b);
        nid.dwInfoFlags = NIIF_INFO;
        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
            eprintln!("notification: the notification area refused an icon");
            let _ = DestroyWindow(hwnd);
            return Ok(());
        }
        // the balloon needs the window's messages handled while it is on screen
        let until = Instant::now() + Duration::from_secs(10);
        let mut msg = MSG::default();
        while Instant::now() < until {
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}
