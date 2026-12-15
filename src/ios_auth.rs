//! What iOS tells the app about itself: the kind of device (`UIDevice.model`, this
//! device's name in other devices' notes) and strings from its Info.plist.
//!
//! The classes come from the Objective-C runtime by name, which spares a bindings crate.
//! Unwired in this fork (the sign-in sheet was cloud's); kept for the shape.
#![allow(dead_code)]

use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::NSString;

/// The kind of device, "iPhone" or "iPad" (`UIDevice.model`): this device's name in other
/// devices' notes. The user's own name for it needs an entitlement since iOS 16.
pub fn device_model() -> Option<String> {
    unsafe {
        let cls = AnyClass::get(c"UIDevice")?;
        let d: *mut AnyObject = msg_send![cls, currentDevice];
        if d.is_null() {
            return None;
        }
        let m: *mut AnyObject = msg_send![d, model];
        let s = m.cast::<NSString>().as_ref()?.to_string();
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    }
}

/// A string of the app's Info.plist (None when missing or empty).
pub fn info(key: &str) -> Option<String> {
    unsafe {
        let cls = AnyClass::get(c"NSBundle")?;
        let bundle: *mut AnyObject = msg_send![cls, mainBundle];
        if bundle.is_null() {
            return None;
        }
        let v: *mut AnyObject =
            msg_send![bundle, objectForInfoDictionaryKey: &*NSString::from_str(key)];
        let s = v.cast::<NSString>().as_ref()?;
        let s = s.to_string();
        // An unset build variable stays as `$(NAME)` in a hand-assembled bundle.
        (!s.trim().is_empty() && !s.starts_with("$(")).then(|| s.trim().to_string())
    }
}

/// The app's key window, where the sheet hangs.
pub(crate) fn key_window() -> *mut AnyObject {
    unsafe {
        let Some(app_cls) = AnyClass::get(c"UIApplication") else {
            return std::ptr::null_mut();
        };
        let app: *mut AnyObject = msg_send![app_cls, sharedApplication];
        if app.is_null() {
            return std::ptr::null_mut();
        }
        let scenes: *mut AnyObject = msg_send![app, connectedScenes];
        let all: *mut AnyObject = msg_send![scenes, allObjects];
        let n: usize = msg_send![all, count];
        let mut fallback: *mut AnyObject = std::ptr::null_mut();
        for i in 0..n {
            let scene: *mut AnyObject = msg_send![all, objectAtIndex: i];
            let Some(ws) = AnyClass::get(c"UIWindowScene") else {
                continue;
            };
            let is: bool = msg_send![scene, isKindOfClass: ws];
            if !is {
                continue;
            }
            let key: *mut AnyObject = msg_send![scene, keyWindow];
            if !key.is_null() {
                return key;
            }
            let windows: *mut AnyObject = msg_send![scene, windows];
            let first: *mut AnyObject = msg_send![windows, firstObject];
            if fallback.is_null() {
                fallback = first
            }
        }
        fallback
    }
}
