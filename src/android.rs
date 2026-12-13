//! Android (docs/design/android.md): the app is a shared library that `QuietActivity`
//! (packaging/android) loads; the Activity owns the run loop and calls in through JNI
//! (vendor/gpui_android). `start` comes once, with the first surface: the app's own
//! directories become HOME and TMPDIR (so `dirs`, the library, settings and the sync
//! state all land in app-private storage), the session store becomes the Android
//! Keystore's, then the same `main` as everywhere else runs, its window drawn on that
//! surface.

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The Activity, for calls into QuietActivity from any thread.
static HOST: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

/// Called by `GpuiActivity` with its first surface; 1 when the app started. On Android this is the
/// process's entry point, and `main` (which never runs on its own here) is called once from it.
#[unsafe(no_mangle)]
#[allow(clippy::main_recursion)]
pub extern "system" fn Java_org_holool_gpui_GpuiNative_start(
    mut env: JNIEnv,
    _: JClass,
    activity: JObject,
    surface: JObject,
    width: i32,
    height: i32,
    scale: f32,
) -> u8 {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> anyhow::Result<()> {
        if let (Ok(vm), Ok(a)) = (env.get_java_vm(), env.new_global_ref(&activity)) {
            let _ = HOST.set((vm, a));
        }
        // Before anything reads the environment.
        if let Some(home) = dir(&mut env, &activity, "getFilesDir") {
            unsafe { std::env::set_var("HOME", &home) }
        }
        if let Some(tmp) = dir(&mut env, &activity, "getCacheDir") {
            unsafe { std::env::set_var("TMPDIR", &tmp) }
        }
        for (k, v) in env_extras(&mut env, &activity) {
            unsafe { std::env::set_var(k, v) }
        }
        keystore(&mut env, &activity);
        if let Some(m) = string(&mut env, &activity, "deviceName") {
            fdl_core::store::set_device_name(&m)
        }
        gpui_android::initialize(&mut env, activity, surface, width, height, scale)?;
        crate::main();
        Ok(())
    }));
    match r {
        Ok(Ok(())) => 1,
        Ok(Err(e)) => {
            crate::logging::write(&format!("android start failed: {e:#}"));
            0
        }
        Err(_) => 0,
    }
}

/// `activity.<method>()` (a `java.io.File`) as a path.
fn dir(env: &mut JNIEnv, activity: &JObject, method: &str) -> Option<PathBuf> {
    let f = env
        .call_method(activity, method, "()Ljava/io/File;", &[])
        .and_then(|v| v.l())
        .ok()?;
    let p = env
        .call_method(&f, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .ok()?;
    let p: String = env.get_string(&JString::from(p)).ok()?.into();
    Some(PathBuf::from(p))
}

/// `activity.<method>()` returning a String; None (and the exception cleared) if it failed.
pub(crate) fn string(env: &mut JNIEnv, activity: &JObject, method: &str) -> Option<String> {
    let v = match env
        .call_method(activity, method, "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
    {
        Ok(v) => v,
        Err(_) => {
            let _ = env.exception_clear();
            return None;
        }
    };
    if v.is_null() {
        return None;
    }
    env.get_string(&JString::from(v)).ok().map(Into::into)
}

/// Variables a debug build's launcher passed in the intent's `env` extras (`KEY=value`
/// lines): `QUIET_CLOUD_API` and the staging test sign-in for automated runs. Release
/// builds ignore them (QuietActivity reads them only when debuggable).
fn env_extras(env: &mut JNIEnv, activity: &JObject) -> Vec<(String, String)> {
    string(env, activity, "launchEnv")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.to_string()))
        .filter(|(k, _)| k.starts_with("QUIET_"))
        .collect()
}

/// The session key goes in the Android Keystore (SharedPreferences encrypted with a key
/// that never leaves it); without it, the core falls back to a file only this app can read.
fn keystore(env: &mut JNIEnv, activity: &JObject) {
    let Ok(ctx) = env
        .call_method(
            activity,
            "getApplicationContext",
            "()Landroid/content/Context;",
            &[],
        )
        .and_then(|v| v.l())
    else {
        let _ = env.exception_clear();
        return;
    };
    let store = android_native_keyring_store::AndroidContext::new(env, &ctx)
        .map_err(|e| e.to_string())
        .and_then(|c| {
            android_native_keyring_store::Store::new_with_context(c, Default::default())
                .map_err(|e| e.to_string())
        });
    match store {
        Ok(s) => keyring_core::set_default_store(s),
        Err(e) => crate::logging::write(&format!("android keystore unavailable: {e}")),
    }
}

/// The system's Back (the button, or the swipe in from either side): what Esc would close goes
/// first (a menu, a picker, a dialog; Radix's order), then a phone's drawer, then the page goes back a level (the
/// phone's 「‹」), and at the top level the app goes to the background as Android's own apps do
/// (QuietActivity keeps it, it isn't closed). The Activity hides an open keyboard before this.
pub(crate) fn install_back() {
    gpui_android::on_back(|cx| {
        let Some(h) = cx
            .windows()
            .into_iter()
            .find_map(|w| w.downcast::<crate::app::Workspace>())
        else {
            return false;
        };
        let Ok(ws) = h.entity(cx) else { return false };
        // The editor's own menus and selections first; then, the editor out of the way (it spends Esc
        // on selecting its block, which Back is not), what Esc closes in the window.
        let closed = gpui::AppContext::update_window(cx, h.into(), |_, window, cx| {
            let editor = ws.read(cx).editor.clone();
            if let Some(e) = editor {
                if e.update(cx, |e, cx| e.back(window, cx)) {
                    return true;
                }
                if e.read(cx).focus.is_focused(window) {
                    window.blur(cx);
                }
            }
            gpui::Keystroke::parse("escape").is_ok_and(|k| window.dispatch_keystroke(k, cx))
        })
        .unwrap_or(false);
        closed
            || h.update(cx, |w, window, cx| {
                // A phone's drawer closes before the page goes back.
                if w.sidebar_open && w.drawer(window) {
                    w.sidebar_open = false;
                    cx.notify();
                    return true;
                }
                if w.back_target().is_none() {
                    return false;
                }
                w.go_back(window, cx);
                true
            })
            .unwrap_or(false)
    });
}

/// Runs `f` with this thread's JNI env and the Activity (any thread; app classes are reached
/// through the Activity, since a native thread's class loader can't find them). None before
/// `start`, or when `f` threw.
pub(crate) fn with_activity<T>(
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
) -> Option<T> {
    let (vm, activity) = HOST.get()?;
    let mut env = vm.attach_current_thread().ok()?;
    match f(&mut env, activity.as_obj()) {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = env.exception_clear();
            None
        }
    }
}

/// Calls `QuietActivity.<method>` (a void method) from any thread.
fn call(method: &str, sig: &str, args: &[JValue]) -> bool {
    let Some((vm, activity)) = HOST.get() else {
        return false;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return false;
    };
    if env
        .call_method(activity.as_obj(), method, sig, args)
        .is_err()
    {
        let _ = env.exception_clear();
        return false;
    }
    true
}

/// Opens `url` in the browser (GpuiActivity.openUrl), from any thread.
#[allow(dead_code)] // the vendored backend's link handling calls in here (gpui_android)
pub fn open_url(url: &str) {
    let Some((vm, _)) = HOST.get() else { return };
    let Ok(env) = vm.attach_current_thread() else {
        return;
    };
    let Ok(u) = env.new_string(url) else { return };
    call("openUrl", "(Ljava/lang/String;)V", &[JValue::Object(&u)]);
}

/// A system notification (a reminder, a sync message) through the Activity's NotificationManager;
/// `note` is what a tap on it hands back through `take_notification_click`.
pub(crate) fn notify(title: &str, body: &str, note: Option<&str>) {
    with_activity(|env, a| {
        let t = env.new_string(title)?;
        let b = env.new_string(body)?;
        let n = match note {
            Some(n) => env.new_string(n)?.into(),
            None => JObject::null(),
        };
        env.call_method(
            a,
            "notify",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&t), JValue::Object(&b), JValue::Object(&n)],
        )?;
        Ok(())
    });
}

/// The note whose notification the user tapped since the last call (the Activity keeps the one the
/// intent carried, at launch or through `onNewIntent`).
pub(crate) fn take_notification_click() -> Option<String> {
    with_activity(|env, a| {
        let v = env
            .call_method(a, "takeClickedNote", "()Ljava/lang/String;", &[])?
            .l()?;
        if v.is_null() {
            return Ok(None);
        }
        Ok(env.get_string(&JString::from(v)).ok().map(Into::into))
    })
    .flatten()
}
