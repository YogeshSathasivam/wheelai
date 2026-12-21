//! Apps that embed Chromium, as Electron apps and Microsoft Teams do: switching on their
//! accessibility tree, and telling when they hide their focus from assistive apps.
use super::{attr, element, exe_path, owned, set};
use accessibility_sys::{
    AXUIElementCopyAttributeValue, AXUIElementCreateApplication, kAXErrorNoValue,
};
use core_foundation::{
    base::{CFType, TCFType},
    boolean::CFBoolean,
    number::CFNumber,
    string::CFString,
};
use std::ptr;

/// Switches on the app's accessibility tree: Electron's switch, else Chromium's for apps that
/// embed it. `Some(true)` when it was already on, `Some(false)` when it was switched on now and
/// the tree is still being built, and `None` when the app takes neither.
pub(super) fn wake(root: &CFType, pid: i32) -> Option<bool> {
    if is_on(root, "AXManualAccessibility") {
        return Some(true);
    }
    if switch_on(root, "AXManualAccessibility") {
        return Some(false);
    }
    if !chromium(pid) {
        return None;
    }
    if is_on(root, "AXEnhancedUserInterface") {
        return Some(true);
    }
    switch_on(root, "AXEnhancedUserInterface").then_some(false)
}
/// Turns on an app's accessibility switch and reads it back: it may report an error while
/// taking effect.
fn switch_on(root: &CFType, name: &str) -> bool {
    let on = CFBoolean::true_value();
    let _ = set(root, name, &on.as_CFType());
    is_on(root, name)
}
/// Whether an app's accessibility switch reads as on.
fn is_on(root: &CFType, name: &str) -> bool {
    attr(root, name).is_ok_and(|v| {
        v.downcast::<CFBoolean>()
            .map(bool::from)
            .or_else(|| {
                v.downcast::<CFNumber>()
                    .and_then(|n| n.to_i64())
                    .map(|n| n != 0)
            })
            .unwrap_or(false)
    })
}
/// Whether the app running as `pid` embeds Chromium, by its bundle's frameworks: by name, or by
/// the resource file every Chromium build carries, for apps that rename theirs, as ChatGPT's
/// "Codex Framework" does.
fn chromium(pid: i32) -> bool {
    let Ok(path) = exe_path(pid) else {
        return false;
    };
    let Some(end) = path.find(".app/") else {
        return false;
    };
    std::fs::read_dir(format!("{}Contents/Frameworks", &path[..end + 5])).is_ok_and(|list| {
        list.flatten().any(|f| {
            chromium_framework(&f.file_name().to_string_lossy())
                || f.path().join("Resources/chrome_100_percent.pak").is_file()
        })
    })
}
/// Electron, the Chromium Embedded Framework, or Microsoft's Edge WebView2.
fn chromium_framework(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "electron framework",
        "chromium embedded framework",
        "webview2",
    ]
    .iter()
    .any(|m| name.contains(m))
}
/// Whether `pid` is the front app and reports no focused element, as Chromium-based apps such
/// as Teams and Claude do while another app's panel, WheelAI's overlay among them, has the
/// keyboard.
pub(super) fn unfocused(pid: i32) -> bool {
    let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication();
    if front.map(|a| a.processIdentifier()) != Some(pid) {
        return false;
    }
    let Ok(root) = owned(unsafe { AXUIElementCreateApplication(pid).cast() }) else {
        return false;
    };
    let Ok(e) = element(&root) else {
        return false;
    };
    let mut value = ptr::null();
    let name = CFString::new("AXFocusedUIElement");
    let err = unsafe { AXUIElementCopyAttributeValue(e, name.as_concrete_TypeRef(), &mut value) };
    if !value.is_null() {
        let _ = owned(value);
    }
    err == kAXErrorNoValue
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chromium_is_found_by_its_frameworks() {
        // Claude, Slack and VS Code; Microsoft Teams; apps built on CEF.
        assert!(chromium_framework("Electron Framework.framework"));
        assert!(chromium_framework("MSWebView2.framework"));
        assert!(chromium_framework("Chromium Embedded Framework.framework"));
        assert!(!chromium_framework("Sparkle.framework"));
        assert!(!chromium_framework("WebKit.framework"));
    }
}
