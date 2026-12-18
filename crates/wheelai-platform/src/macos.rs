//! Selections through the macOS Accessibility API. AX objects stay on their owning thread.
//! Password fields, WheelAI itself and excluded apps are refused, and every edit is read back.
use accessibility_sys::*;
use core_foundation::{
    base::{CFRange, CFType, CFTypeRef, TCFType},
    bundle::CFBundle,
    string::CFString,
    url::CFURL,
};
use std::ptr;
use wheelai_core::{Check, Selection, validate_text};
#[path = "paste.rs"]
mod paste;

unsafe extern "C" {
    fn proc_pidpath(pid: i32, buffer: *mut std::ffi::c_void, size: u32) -> i32;
}
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}
/// Gives typing back to the app the user was in. The overlay takes the keyboard for the wheel
/// and the prompts, and Rune cannot release it on macOS, so Return after an action would reach
/// WheelAI instead of, say, the chat being edited. Ordering the key panel out and straight back
/// in without making it key moves the keyboard back to the active app's window.
pub fn return_keys() {
    use objc2::{ClassType, MainThreadMarker, runtime::NSObjectProtocol};
    use objc2_app_kit::{NSApplication, NSPanel};
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(window) = NSApplication::sharedApplication(mtm).keyWindow() else {
        return;
    };
    if window.isKindOfClass(NSPanel::class()) {
        window.orderOut(None);
        window.orderFrontRegardless();
    }
}
/// Asks macOS to list this exact build under Accessibility and show its permission prompt.
/// Opening System Settings alone is not enough after a rebuild: the old entry stays matched to
/// the previous signature.
pub fn request_trust() -> bool {
    use core_foundation::{boolean::CFBoolean, dictionary::CFDictionary};
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) }
}
fn owned(raw: CFTypeRef) -> Check<CFType> {
    if raw.is_null() {
        return Err("Accessibility unavailable");
    }
    // All callers transfer exactly one Create or Copy reference.
    Ok(unsafe { CFType::wrap_under_create_rule(raw) })
}
fn element(v: &CFType) -> Check<AXUIElementRef> {
    if v.type_of() != unsafe { AXUIElementGetTypeID() } {
        return Err("Unknown control");
    }
    Ok(v.as_CFTypeRef().cast_mut().cast())
}
fn attr(obj: &CFType, key: &str) -> Check<CFType> {
    let mut value = ptr::null();
    let name = CFString::new(key);
    if unsafe {
        AXUIElementCopyAttributeValue(element(obj)?, name.as_concrete_TypeRef(), &mut value)
    } != 0
    {
        return Err("Control unavailable");
    }
    owned(value)
}
fn string(value: CFType) -> Check<String> {
    value
        .downcast::<CFString>()
        .map(|s| s.to_string())
        .ok_or("Unexpected text type")
}
fn range(obj: &CFType) -> Check<CFRange> {
    let v = attr(obj, "AXSelectedTextRange")?;
    let mut r = CFRange::init(0, 0);
    if v.type_of() != unsafe { AXValueGetTypeID() }
        || !unsafe {
            AXValueGetValue(
                v.as_CFTypeRef().cast_mut().cast(),
                kAXValueTypeCFRange,
                ptr::from_mut(&mut r).cast(),
            )
        }
        || r.location < 0
        || r.length < 0
        || r.location.checked_add(r.length).is_none()
    {
        return Err("Invalid range");
    }
    Ok(r)
}
fn range_value(r: CFRange) -> Check<CFType> {
    owned(unsafe { AXValueCreate(kAXValueTypeCFRange, ptr::from_ref(&r).cast()).cast() })
}
fn read_at(obj: &CFType, r: CFRange) -> Check<String> {
    let mut value = ptr::null();
    if unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            element(obj)?,
            CFString::new("AXStringForRange").as_concrete_TypeRef(),
            range_value(r)?.as_CFTypeRef(),
            &mut value,
        )
    } != 0
    {
        return Err("Unverifiable selection");
    }
    string(owned(value)?)
}
fn set(obj: &CFType, key: &str, value: &CFType) -> Check<()> {
    if unsafe {
        AXUIElementSetAttributeValue(
            element(obj)?,
            CFString::new(key).as_concrete_TypeRef(),
            value.as_CFTypeRef(),
        )
    } != 0
    {
        return Err("Cannot confirm edit. Inspect the draft.");
    }
    Ok(())
}
#[derive(PartialEq)]
pub struct Focus {
    pid: i32,
    field: CFType,
    writable: bool,
}
fn settable(field: &CFType, name: &str) -> bool {
    let mut yes = 0;
    element(field).is_ok_and(|e| unsafe {
        AXUIElementIsAttributeSettable(e, CFString::new(name).as_concrete_TypeRef(), &mut yes) == 0
    }) && yes != 0
}
/// The app bundle that owns `pid`: its folder name and bundle identifier.
fn app(pid: i32) -> Check<(String, String, String)> {
    let mut buf = [0u8; 4096];
    if unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), 4096) } <= 0 {
        return Err("Cannot verify source");
    }
    let path = std::ffi::CStr::from_bytes_until_nul(&buf)
        .map_err(|_| "Unknown source")?
        .to_str()
        .map_err(|_| "Unknown source")?;
    let exe = path.rsplit('/').next().unwrap_or_default().to_string();
    let Some(end) = path.find(".app/") else {
        return Ok((exe.clone(), String::new(), exe));
    };
    let dir = &path[..end + 4];
    let name = dir
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".app");
    let id = CFURL::from_path(dir, true)
        .and_then(CFBundle::new)
        .and_then(|b| {
            b.info_dictionary()
                .find(CFString::new("CFBundleIdentifier"))
                .map(|v| v.clone())
        })
        .and_then(|v| v.downcast::<CFString>())
        .map(|v| v.to_string())
        .unwrap_or_default();
    Ok((name.to_string(), id, exe))
}
/// Electron apps build their accessibility tree only when an assistive app asks, through
/// `AXManualAccessibility` on the application element (electronjs.org, Accessibility tutorial).
/// Asked once, it stays on for that app until it quits. Only a shortcut (`patient`) waits for
/// the tree, and only the first time: the background check for the floating button runs on the
/// main thread every few frames, so waiting there froze WheelAI whenever an Electron app with no
/// focused field was in front.
fn reveal(root: &CFType, pid: i32, patient: bool) -> Check<CFType> {
    let fresh = !listed(&REVEALED, pid);
    if fresh {
        let on = core_foundation::boolean::CFBoolean::true_value();
        set(root, "AXManualAccessibility", &on.as_CFType())
            .map_err(|_| "Click into some text first")?;
        note(&REVEALED, pid);
    }
    let tries = if patient && fresh { 30 } else { 0 };
    for i in 0..=tries {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if let Ok(f) = attr(root, "AXFocusedUIElement") {
            return Ok(f);
        }
    }
    Err("Click into some text first")
}
fn focus(excluded: &[String], patient: bool) -> Check<Focus> {
    if !trusted() {
        return Err("Allow Accessibility for WheelAI in System Settings");
    }
    let front = objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .ok_or("No active app")?;
    let pid = front.processIdentifier();
    if pid as u32 == std::process::id() {
        return Err("Select text in another app");
    }
    let root = owned(unsafe { AXUIElementCreateApplication(pid).cast() })?;
    let field = match attr(&root, "AXFocusedUIElement") {
        Ok(f) => f,
        Err(_) => reveal(&root, pid, patient)?,
    };
    let mut owner = 0;
    if unsafe { AXUIElementGetPid(element(&field)?, &mut owner) } != 0 || owner != pid {
        return Err("Cannot verify source");
    }
    let (name, id, exe) = app(pid)?;
    if excluded.iter().any(|e| {
        [&name, &id, &exe]
            .iter()
            .any(|v| !v.is_empty() && v.eq_ignore_ascii_case(e.trim()))
    }) {
        return Err("WheelAI is off in this app");
    }
    let role = string(attr(&field, "AXRole")?)?;
    let subrole = attr(&field, "AXSubrole")
        .and_then(string)
        .unwrap_or_default();
    if role == "AXSecureTextField" || subrole == "AXSecureTextField" {
        return Err("Password fields are never read");
    }
    if !matches!(role.as_str(), "AXTextArea" | "AXTextField" | "AXComboBox") {
        return Err("Select text in an editable field");
    }
    // Some editors only expose their value as settable; those take the paste fallback.
    let writable = settable(&field, "AXSelectedText") || settable(&field, "AXValue");
    Ok(Focus {
        pid,
        field,
        writable,
    })
}
/// The text in `r`: by range where the app supports it, else the live selection.
fn read(field: &CFType, r: CFRange) -> Check<String> {
    read_at(field, r).or_else(|_| {
        if range(field)? != r {
            return Err("Unverifiable selection");
        }
        string(attr(field, "AXSelectedText")?)
    })
}
#[derive(PartialEq)]
pub struct Marker {
    focus: Focus,
    range: CFRange,
}
/// The selection in the front app, checked without waiting: for the floating button.
pub fn marker(excluded: &[String]) -> Check<Marker> {
    find(excluded, false)
}
fn find(excluded: &[String], patient: bool) -> Check<Marker> {
    let focus = focus(excluded, patient)?;
    let r = range(&focus.field).map_err(|_| "Select some text first")?;
    if r.length == 0 {
        return Err("Select some text first");
    }
    if r.length > 20000 {
        return Err("Select a shorter passage");
    }
    Ok(Marker { focus, range: r })
}

pub struct Snapshot {
    source: Focus,
    span: CFRange,
    content: String,
    around: Around,
}
/// What surrounds a selection, to prove an edit changed it and nothing else.
struct Around {
    before: String,
    after: String,
    total: Option<isize>,
}
fn units(s: &str) -> isize {
    s.encode_utf16().count() as isize
}
/// How many UTF-16 units the field holds.
fn total(field: &CFType) -> Option<isize> {
    attr(field, "AXNumberOfCharacters")
        .ok()
        .and_then(|v| v.downcast::<core_foundation::number::CFNumber>())
        .and_then(|n| n.to_i64())
        .map(|n| n as isize)
        .or_else(|| {
            attr(field, "AXValue")
                .and_then(string)
                .ok()
                .map(|v| units(&v))
        })
}
fn around(field: &CFType, span: CFRange) -> Around {
    const NEAR: isize = 32;
    let total = total(field);
    let pre = span.location.min(NEAR);
    let before = read_at(field, CFRange::init(span.location - pre, pre)).unwrap_or_default();
    let end = span.location + span.length;
    let after = total
        .map(|t| (t - end).clamp(0, NEAR))
        .and_then(|n| read_at(field, CFRange::init(end, n)).ok())
        .unwrap_or_default();
    Around {
        before,
        after,
        total,
    }
}
pub fn capture(excluded: &[String]) -> Check<Snapshot> {
    let Marker { focus, range: r } = find(excluded, true)?;
    let content = read(&focus.field, r)?;
    validate_text(&content)?;
    let around = around(&focus.field, r);
    Ok(Snapshot {
        source: focus,
        span: r,
        content,
        around,
    })
}
/// Text as apps store it back: some turn line breaks into `\r` or spaces into no-break spaces.
fn plain(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\u{a0}', " ")
}
/// Apps, by process, that ignored a direct edit and took a paste: later edits paste at once
/// instead of waiting to see the direct edit fail. Every paste is still verified.
type Pids = std::sync::Mutex<Vec<i32>>;
/// Apps that ignored a direct edit and take the paste fallback at once.
static PASTING: Pids = Pids::new(Vec::new());
/// Apps already asked to build their accessibility tree.
static REVEALED: Pids = Pids::new(Vec::new());
fn listed(list: &Pids, pid: i32) -> bool {
    list.lock().is_ok_and(|p| p.contains(&pid))
}
fn note(list: &Pids, pid: i32) {
    if let Ok(mut p) = list.lock()
        && !p.contains(&pid)
    {
        if p.len() >= 64 {
            p.remove(0);
        }
        p.push(pid)
    }
}
impl Snapshot {
    /// Whether the field now holds `value` in place of this selection, with the same text on
    /// either side and the length that implies.
    fn shows(&self, value: &str) -> bool {
        let field = &self.source.field;
        let a = &self.around;
        if let Some(t) = a.total
            && total(field) != Some(t - self.span.length + units(value))
        {
            return false;
        }
        let whole = format!("{}{value}{}", a.before, a.after);
        let start = self.span.location - units(&a.before);
        match read_at(field, CFRange::init(start, units(&whole))) {
            Ok(v) => plain(&v) == plain(&whole),
            Err(_) => attr(field, "AXValue")
                .and_then(string)
                .is_ok_and(|v| plain(&v).contains(&plain(&whole))),
        }
    }
    /// Checks until the field shows `value`; some apps apply edits a moment later.
    fn settled(&self, value: &str, tries: u32) -> bool {
        for _ in 0..tries {
            if self.shows(value) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(25))
        }
        false
    }
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn writable(&self) -> bool {
        self.source.writable
    }
    fn current(&self) -> bool {
        focus(&[], false).is_ok_and(|f| f == self.source)
            && read(&self.source.field, self.span).is_ok_and(|v| plain(&v) == plain(&self.content))
    }
    fn replace(&self, value: &str) -> Check<Self> {
        validate_text(value)?;
        if !self.source.writable {
            return Err("This app doesn't allow edits");
        }
        if !self.current() {
            return Err("Text changed. Original kept.");
        }
        let field = &self.source.field;
        if range(field) != Ok(self.span) {
            set(field, "AXSelectedTextRange", &range_value(self.span)?)?;
            // Browsers move the selection a moment after accepting the request.
            for _ in 0..20 {
                if range(field) == Ok(self.span) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            if range(field) != Ok(self.span) || !self.current() {
                return Err("Text changed. Original kept.");
            }
        }
        let span = CFRange::init(self.span.location, value.encode_utf16().count() as isize);
        let pid = self.source.pid;
        let direct = !listed(&PASTING, pid)
            && settable(field, "AXSelectedText")
            && set(field, "AXSelectedText", &CFString::new(value).as_CFType()).is_ok();
        if !(direct && self.settled(value, 24)) {
            // Many web and Electron editors accept the write and ignore it, leaving the
            // original selected. Only then is it safe to paste over the same selection.
            if !self.current() || range(field) != Ok(self.span) {
                return Err("Edit uncertain. Check your text.");
            }
            paste::paste(pid, value, || self.settled(value, 60))?;
            note(&PASTING, pid);
        }
        Ok(Self {
            around: Around {
                before: self.around.before.clone(),
                after: self.around.after.clone(),
                total: self
                    .around
                    .total
                    .map(|t| t - self.span.length + units(value)),
            },
            source: Focus {
                pid: self.source.pid,
                field: self.source.field.clone(),
                writable: true,
            },
            span,
            content: value.into(),
        })
    }
}

pub fn dragging() -> bool {
    objc2_app_kit::NSEvent::pressedMouseButtons() != 0
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Replaces the frontmost app's selection (or all of its focused field when nothing is
    /// selected), undoes, and checks the field is exactly as before. Use synthetic text only.
    #[test]
    #[ignore = "Edits the focused field of the frontmost app, then undoes it"]
    fn frontmost_field() {
        let f = focus(&[], true).unwrap();
        let original = string(attr(&f.field, "AXValue").unwrap()).unwrap();
        let all = CFRange::init(0, units(&original));
        if range(&f.field).is_ok_and(|r| r.length == 0) {
            let _ = set(&f.field, "AXSelectedTextRange", &range_value(all).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            // Editors that ignore an accessibility selection still take their own Select All.
            if range(&f.field).map(|r| r.length) != Ok(all.length) {
                assert!(paste::press(&paste::menu_item(f.pid, "a").unwrap()));
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        }
        let t = wheelai_core::Transaction::begin(capture(&[]).unwrap()).unwrap();
        let start = std::time::Instant::now();
        let edited = format!("{} (edited)", t.text().trim());
        let undo = t.apply(&edited, 8).unwrap();
        eprintln!("Apply {:?}", start.elapsed());
        undo.restore().unwrap();
        // Browsers refresh the field's whole value a moment after the edit itself.
        let back = (0..20).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            attr(&f.field, "AXValue")
                .and_then(string)
                .is_ok_and(|v| plain(&v) == plain(&original))
        });
        assert!(back, "original not restored");
    }
}
