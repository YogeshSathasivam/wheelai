//! Reading the selection through UI Automation (docs/windows/native.md §5.2): the steps refuse
//! WheelAI itself, administrator apps, terminals, excluded apps, unverifiable sources and
//! password fields before any text is read.
use super::target::{self, class_of, pid_of};
use super::worker::{Held, Rung, Worker};
use std::sync::Mutex;
use std::time::Duration;
use wheelai_core::{Check, validate_text};
use windows::Win32::{
    Foundation::{HWND, VARIANT_FALSE},
    System::{
        Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound},
        Variant::{VT_BOOL, VariantClear},
    },
    UI::{
        Accessibility::*,
        WindowsAndMessaging::{
            ES_PASSWORD, GA_ROOT, GWL_STYLE, GetAncestor, GetForegroundWindow, GetWindowLongW,
            IsWindow,
        },
    },
};

const NO_FIELD: &str = "Click into some text first";
const NOT_EDITABLE: &str = "Select text in an editable field";
const NOTHING: &str = "Select some text first";
const UNVERIFIED: &str = "Cannot verify source";
/// Characters of context kept on each side of a selection, as on macOS.
const NEAR: i32 = 32;
/// The window class of Chromium's web content, in browsers and Electron and WebView2 apps.
const CHROMIUM: &str = "Chrome_RenderWidgetHostHWND";
/// Windows whose selection `EM_REPLACESEL` replaces (rung R1).
const EDITS: &[&str] = &["Edit", "RichEdit20W", "RICHEDIT50W", "RichEditD2DPT"];

pub(super) use crate::plain;
/// Line breaks as `\n` only, whatever the app uses.
pub(super) fn lines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}
pub(super) fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The selection in the front app, checked without waiting: for the floating button.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    hwnd: isize,
    element: Vec<i32>,
    digest: u64,
    len: usize,
}
/// What a successful check found.
pub(super) struct Found {
    element: IUIAutomationElement,
    pattern: IUIAutomationTextPattern,
    range: IUIAutomationTextRange,
    src: HWND,
    window: HWND,
    text: String,
    writable: bool,
    app: wheelai_core::Source,
}

/// Chromium apps whose accessibility tree was already waited for.
static WOKEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
fn woken(pid: u32) -> bool {
    WOKEN.lock().is_ok_and(|p| p.contains(&pid))
}
fn wake(pid: u32) {
    if let Ok(mut p) = WOKEN.lock()
        && !p.contains(&pid)
    {
        if p.len() >= 64 {
            p.remove(0);
        }
        p.push(pid)
    }
}

/// The nearest window at or above `element`.
fn window_of(w: &Worker, element: &IUIAutomationElement) -> Option<HWND> {
    let own = unsafe { element.CurrentNativeWindowHandle() }.ok();
    if let Some(h) = own.filter(|h| !h.is_invalid()) {
        return Some(h);
    }
    let walker = unsafe { w.uia.ControlViewWalker() }.ok()?;
    let mut at = element.clone();
    for _ in 0..64 {
        at = unsafe { walker.GetParentElement(&at) }.ok()?;
        if let Some(h) = unsafe { at.CurrentNativeWindowHandle() }
            .ok()
            .filter(|h| !h.is_invalid())
        {
            return Some(h);
        }
    }
    None
}
/// Whether the web page `element` is on, or one that page is in, has an address that passes.
/// Browsers give a page's address as the value of its document.
pub(super) fn in_page(
    w: &Worker,
    element: &IUIAutomationElement,
    test: impl Fn(&str) -> bool,
) -> bool {
    let Ok(walker) = (unsafe { w.uia.ControlViewWalker() }) else {
        return false;
    };
    let mut at = element.clone();
    for _ in 0..64 {
        let page = unsafe { at.CurrentControlType() } == Ok(UIA_DocumentControlTypeId);
        let address = || unsafe {
            at.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .and_then(|v| v.CurrentValue())
        };
        if page && address().is_ok_and(|a| test(&String::from_utf16_lossy(&a))) {
            return true;
        }
        let Ok(up) = (unsafe { walker.GetParentElement(&at) }) else {
            return false;
        };
        at = up
    }
    false
}
pub(super) fn runtime_id(element: &IUIAutomationElement) -> Vec<i32> {
    let Ok(sa) = (unsafe { element.GetRuntimeId() }) else {
        return vec![];
    };
    if sa.is_null() {
        return vec![];
    }
    let mut out = vec![];
    unsafe {
        if let (Ok(lo), Ok(hi)) = (SafeArrayGetLBound(sa, 1), SafeArrayGetUBound(sa, 1)) {
            for i in lo..=hi.min(lo + 63) {
                let mut v = 0i32;
                if SafeArrayGetElement(sa, &i, (&mut v as *mut i32).cast()).is_ok() {
                    out.push(v)
                }
            }
        }
        let _ = SafeArrayDestroy(sa);
    }
    out
}
fn editable_type(element: &IUIAutomationElement) -> Option<UIA_CONTROLTYPE_ID> {
    let t = unsafe { element.CurrentControlType() }.ok()?;
    (t == UIA_EditControlTypeId || t == UIA_DocumentControlTypeId).then_some(t)
}
/// Whether the range's text is marked as editable. Unknown or mixed counts as read-only.
fn editable_text(range: &IUIAutomationTextRange) -> bool {
    let Ok(mut v) = (unsafe { range.GetAttributeValue(UIA_IsReadOnlyAttributeId) }) else {
        return false;
    };
    let yes = unsafe {
        let inner = &v.Anonymous.Anonymous;
        inner.vt == VT_BOOL && inner.Anonymous.boolVal == VARIANT_FALSE
    };
    let _ = unsafe { VariantClear(&mut v) };
    yes
}
fn writable(element: &IUIAutomationElement, range: &IUIAutomationTextRange) -> bool {
    let value = unsafe {
        element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|v| v.CurrentIsReadOnly())
    };
    value.is_ok_and(|r| !r.as_bool()) || editable_text(range)
}
pub(super) fn read(range: &IUIAutomationTextRange, max: i32) -> Option<String> {
    unsafe { range.GetText(max) }
        .ok()
        .map(|b| String::from_utf16_lossy(&b))
}

/// The field with the keyboard focus, waiting once for a Chromium app to build its tree.
fn field(
    w: &Worker,
    patient: bool,
) -> Check<(
    IUIAutomationElement,
    Option<HWND>,
    Option<IUIAutomationTextPattern>,
)> {
    let mut tries = 0;
    loop {
        let element = unsafe { w.uia.GetFocusedElement() }.map_err(|_| NO_FIELD)?;
        let window = window_of(w, &element);
        let pattern = editable_type(&element).and_then(|_| unsafe {
            element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()
        });
        let pid = window.map(pid_of).unwrap_or_default();
        let asleep =
            pattern.is_none() && window.is_some_and(|h| class_of(h) == CHROMIUM) && !woken(pid);
        // Web content builds its accessibility tree once an assistive client asks for it. Only a
        // shortcut waits for that, and only the first time in each app.
        if !asleep || !patient || tries >= 30 {
            if asleep && patient {
                wake(pid)
            }
            return Ok((element, window, pattern));
        }
        tries += 1;
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Nothing shows selected: "Select some text first", unless the field is VS Code's editor
/// showing none of its text, which means its accessibility support is off.
fn nothing(classes: &str, label: &str, pattern: &IUIAutomationTextPattern) -> &'static str {
    if !crate::monaco::editor(classes) {
        return NOTHING;
    }
    let whole = unsafe { pattern.DocumentRange() }
        .ok()
        .and_then(|r| read(&r, 1001));
    if whole.is_some_and(|w| crate::monaco::hidden(classes, label, &w)) {
        crate::monaco::HIDDEN
    } else {
        NOTHING
    }
}

/// The one passage selected in the field.
fn selected(
    classes: &str,
    label: &str,
    pattern: &IUIAutomationTextPattern,
) -> Check<IUIAutomationTextRange> {
    let ranges = unsafe { pattern.GetSelection() }.map_err(|_| nothing(classes, label, pattern))?;
    match unsafe { ranges.Length() }.unwrap_or(0) {
        0 => return Err(nothing(classes, label, pattern)),
        1 => {}
        _ => return Err("Select one passage"),
    }
    let range = unsafe { ranges.GetElement(0) }.map_err(|_| nothing(classes, label, pattern))?;
    let empty = unsafe {
        range.CompareEndpoints(
            TextPatternRangeEndpoint_Start,
            &range,
            TextPatternRangeEndpoint_End,
        )
    }
    .map_err(|_| nothing(classes, label, pattern))?
        == 0;
    if empty {
        return Err(nothing(classes, label, pattern));
    }
    Ok(range)
}
/// Every check, in order, up to the selected text.
pub(super) fn find(w: &Worker, excluded: &[String], patient: bool) -> Check<Found> {
    let src = unsafe { GetForegroundWindow() };
    if src.is_invalid() {
        return Err("No active app");
    }
    let names = target::reach(pid_of(src))?;
    target::allowed(&names, &class_of(src), excluded)?;
    let (element, window, pattern) = field(w, patient)?;
    // The field must sit in the front window, in the process that owns its window.
    let window = window.ok_or(UNVERIFIED)?;
    let pid = unsafe { element.CurrentProcessId() }.map_err(|_| UNVERIFIED)? as u32;
    if unsafe { GetAncestor(window, GA_ROOT) } != src || pid_of(window) != pid {
        return Err(UNVERIFIED);
    }
    let names = if pid == pid_of(src) {
        names
    } else {
        target::reach(pid)?
    };
    let class = class_of(window);
    target::allowed(&names, &class, excluded)?;
    let app = names.source();
    let edit_password = class.eq_ignore_ascii_case("Edit")
        && unsafe { GetWindowLongW(window, GWL_STYLE) } & ES_PASSWORD != 0;
    if edit_password || unsafe { element.CurrentIsPassword() }.is_ok_and(|p| p.as_bool()) {
        return Err("Password fields are never read");
    }
    let classes = unsafe { element.CurrentClassName() }
        .map(|c| String::from_utf16_lossy(&c))
        .unwrap_or_default();
    if crate::terminals::is_web_terminal(&classes) {
        return Err(crate::terminals::REFUSED);
    }
    let label = unsafe { element.CurrentName() }
        .map(|n| String::from_utf16_lossy(&n))
        .unwrap_or_default();
    let Some(pattern) = pattern else {
        return Err(if class == CHROMIUM {
            NO_FIELD
        } else {
            NOT_EDITABLE
        });
    };
    if !unsafe { element.CurrentIsEnabled() }.is_ok_and(|e| e.as_bool()) {
        return Err(NOT_EDITABLE);
    }
    let range = selected(&classes, &label, &pattern)?;
    let writable = writable(&element, &range);
    if !writable && unsafe { element.CurrentControlType() } == Ok(UIA_DocumentControlTypeId) {
        // A page or document that can't be edited, as opposed to a read-only field.
        return Err(NOT_EDITABLE);
    }
    let text = read(&range, 20001).ok_or(NOTHING)?;
    if crate::monaco::hidden(&classes, &label, &text) {
        return Err(crate::monaco::HIDDEN);
    }
    if units(&text) > 20000 || crate::monaco::partial(&classes, &text) {
        return Err(crate::monaco::REFUSED);
    }
    if text.is_empty() {
        return Err(NOTHING);
    }
    Ok(Found {
        element,
        pattern,
        range,
        src,
        window,
        text,
        writable,
        app,
    })
}
pub(super) fn marker(w: &Worker, excluded: &[String]) -> Check<Marker> {
    use std::hash::{Hash, Hasher};
    let f = find(w, excluded, false)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    plain(&f.text).hash(&mut h);
    Ok(Marker {
        hwnd: f.src.0 as isize,
        element: runtime_id(&f.element),
        digest: h.finish(),
        len: units(&f.text),
    })
}

/// The text just before and just after `range`.
pub(super) fn around(range: &IUIAutomationTextRange) -> (String, String) {
    let side = |start: bool| -> Option<String> {
        unsafe {
            let r = range.Clone().ok()?;
            if start {
                r.MoveEndpointByRange(
                    TextPatternRangeEndpoint_End,
                    range,
                    TextPatternRangeEndpoint_Start,
                )
                .ok()?;
                r.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -NEAR)
                    .ok()?;
            } else {
                r.MoveEndpointByRange(
                    TextPatternRangeEndpoint_Start,
                    range,
                    TextPatternRangeEndpoint_End,
                )
                .ok()?;
                r.MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, NEAR)
                    .ok()?;
            }
            read(&r, 1024)
        }
    };
    (
        side(true).unwrap_or_default(),
        side(false).unwrap_or_default(),
    )
}
/// A captured selection: the held handle, its text, whether it takes edits, its window and app.
pub(super) type Captured = (u64, String, bool, isize, wheelai_core::Source);
pub(super) fn capture(w: &mut Worker, excluded: &[String]) -> Check<Captured> {
    let f = find(w, excluded, true)?;
    let content = lines(&f.text);
    validate_text(&content)?;
    let (before, after) = around(&f.range);
    let rung = if EDITS.iter().any(|c| class_of(f.window) == *c) {
        Rung::Message
    } else {
        Rung::Paste
    };
    let src = f.src.0 as isize;
    let id = w.keep(Held {
        element: f.element,
        pattern: f.pattern,
        range: f.range,
        src: f.src,
        window: f.window,
        rung,
        before,
        after,
        copied: None,
    });
    Ok((id, content, f.writable, src, f.app))
}
/// Whether the held range still reads `content` with the same text either side.
pub(super) fn reads(held: &Held, range: &IUIAutomationTextRange, content: &str) -> bool {
    if !read(range, 20001).is_some_and(|t| plain(&t) == plain(content)) {
        return false;
    }
    let (before, after) = around(range);
    plain(&before) == plain(&held.before) && plain(&after) == plain(&held.after)
}
/// Whether the focused field is still the captured one, in the same front window.
pub(super) fn same_field(w: &Worker, held: &Held) -> bool {
    unsafe {
        GetForegroundWindow() == held.src
            && w.uia
                .GetFocusedElement()
                .and_then(|f| w.uia.CompareElements(&f, &held.element))
                .is_ok_and(|s| s.as_bool())
    }
}
/// Whether a selection is unchanged. While WheelAI's wheel has the keyboard the source can't
/// have the focus, so its window only needs to still be there.
pub(super) fn current(w: &Worker, id: u64, content: &str) -> bool {
    let Some(held) = w.get(id) else {
        return false;
    };
    let ours = pid_of(unsafe { GetForegroundWindow() }) == std::process::id();
    let place = if ours {
        unsafe { IsWindow(Some(held.src)) }.as_bool()
    } else {
        same_field(w, held)
    };
    place && reads(held, &held.range, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_breaks_become_newlines() {
        assert_eq!(lines("a\r\nb\rc\nd"), "a\nb\nc\nd");
        assert_eq!(plain("a\u{a0}b\u{2029}c"), "a b\nc");
        assert_eq!(units("e\u{301}🙂"), 4);
    }
}
