//! Selections through the macOS Accessibility API. AX objects stay on their owning thread.
//! Password fields, WheelAI itself and excluded apps are refused, and every edit is read back.
use crate::plain;
use accessibility_sys::*;
use core_foundation::{
    base::{CFRange, CFType, CFTypeRef, TCFType},
    bundle::CFBundle,
    string::CFString,
    url::CFURL,
};
use std::ptr;
use wheelai_core::{Check, Selection, Source, validate_text};
#[path = "chromium.rs"]
mod chromium;
#[path = "paste.rs"]
mod paste;
mod screen;
use chromium::{unfocused, wake};
pub use screen::mouse_screen;

unsafe extern "C" {
    fn proc_pidpath(pid: i32, buffer: *mut std::ffi::c_void, size: u32) -> i32;
}
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}
/// Nothing to note on macOS: the panel takes keys without activating WheelAI.
pub fn note_keys() {}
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
/// The main screen's room for windows, the menu bar and Dock left out, in points.
pub fn work_area() -> Option<(f32, f32)> {
    let mtm = objc2::MainThreadMarker::new()?;
    let size = objc2_app_kit::NSScreen::mainScreen(mtm)?
        .visibleFrame()
        .size;
    Some((size.width as f32, size.height as f32))
}
/// Whether macOS opened WheelAI as a login item, from the event that launched it. That event is
/// current only while the app finishes launching, on the main thread; at any other time, or for
/// any other launch, this is false.
pub fn opened_at_login() -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    const OPEN_APP: u32 = u32::from_be_bytes(*b"oapp");
    const PROP_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    if objc2::MainThreadMarker::new().is_none() {
        return false;
    }
    // Standard Foundation calls: each returns an object or nil, or a four-character code.
    unsafe {
        let manager: Option<Retained<AnyObject>> =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let Some(manager) = manager else { return false };
        let event: Option<Retained<AnyObject>> = msg_send![&*manager, currentAppleEvent];
        let Some(event) = event else { return false };
        let id: u32 = msg_send![&*event, eventID];
        let data: Option<Retained<AnyObject>> =
            msg_send![&*event, paramDescriptorForKeyword: PROP_DATA];
        let Some(data) = data else { return false };
        let how: u32 = msg_send![&*data, enumCodeValue];
        id == OPEN_APP && how == LOGIN_ITEM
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
    /// The app, by bundle ID (its executable when it has none), for the Insights page.
    app: Source,
}
fn settable(field: &CFType, name: &str) -> bool {
    let mut yes = 0;
    element(field).is_ok_and(|e| unsafe {
        AXUIElementIsAttributeSettable(e, CFString::new(name).as_concrete_TypeRef(), &mut yes) == 0
    }) && yes != 0
}
/// The path of the executable running as `pid`.
fn exe_path(pid: i32) -> Check<String> {
    let mut buf = [0u8; 4096];
    if unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), 4096) } <= 0 {
        return Err("Cannot verify source");
    }
    std::ffi::CStr::from_bytes_until_nul(&buf)
        .map_err(|_| "Unknown source")?
        .to_str()
        .map(String::from)
        .map_err(|_| "Unknown source")
}
/// The app bundle that owns `pid`: its folder name and bundle identifier.
fn app(pid: i32) -> Check<(String, String, String)> {
    let path = &exe_path(pid)?;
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
    Ok((name.to_string(), bundle_id(dir), exe))
}
/// The `CFBundleIdentifier` of the app bundle at `dir`, or empty when it has none.
fn bundle_id(dir: &str) -> String {
    CFURL::from_path(dir, true)
        .and_then(CFBundle::new)
        .and_then(|b| {
            b.info_dictionary()
                .find(CFString::new("CFBundleIdentifier"))
                .map(|v| v.clone())
        })
        .and_then(|v| v.downcast::<CFString>())
        .map(|v| v.to_string())
        .unwrap_or_default()
}
/// Web-based apps build their accessibility tree only when an assistive app asks. Electron apps
/// listen for `AXManualAccessibility` on the application element (electronjs.org, Accessibility
/// tutorial). Other apps that embed Chromium, such as Microsoft Teams with Edge WebView2, listen
/// only for `AXEnhancedUserInterface`, the switch VoiceOver sets (Chromium, "How Chrome
/// Accessibility Works"); it goes only to apps that embed Chromium, as it can slow other apps'
/// window animations. Either may report an error while taking effect, so each is read back.
/// A shortcut (`patient`) checks the switch every time, as an app may turn its tree off again,
/// and waits for the tree: up to 1.5 s when it was just switched on, else briefly, as these apps
/// report no focus for a moment while the keyboard comes back from WheelAI's overlay. The
/// background check for the floating button runs on the main thread every few frames, so it
/// asks once per app and never waits: waiting there froze WheelAI whenever such an app with no
/// focused field was in front.
fn reveal(root: &CFType, pid: i32, patient: bool) -> Check<CFType> {
    let mut tries = 0;
    if patient || !listed(&REVEALED, pid) {
        let Some(was_on) = wake(root, pid) else {
            return Err("Click into some text first");
        };
        note(&REVEALED, pid);
        if patient {
            tries = if was_on { 8 } else { 30 };
        }
    }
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
/// A web field's DOM classes, space-separated; empty outside web content.
/// The field's accessible label, its ARIA label on the web.
fn label(field: &CFType) -> String {
    attr(field, "AXDescription")
        .and_then(string)
        .unwrap_or_default()
}
fn classes(field: &CFType) -> String {
    let Some(list) = attr(field, "AXDOMClassList")
        .ok()
        .and_then(|v| v.downcast::<core_foundation::array::CFArray>())
    else {
        return String::new();
    };
    list.iter()
        .filter(|v| !v.is_null())
        .filter_map(|v| unsafe { CFType::wrap_under_get_rule(*v) }.downcast::<CFString>())
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(" ")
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
    if crate::terminals::is_terminal(&[&id]) || crate::terminals::is_web_terminal(&classes(&field))
    {
        return Err(crate::terminals::REFUSED);
    }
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
    let app = Source::new(if id.is_empty() { &exe } else { &id }, &name);
    Ok(Focus {
        pid,
        field,
        writable,
        app,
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
        // VS Code's editor shows none of its text while its accessibility support is off.
        let shown = attr(&focus.field, "AXValue").and_then(string);
        if shown
            .is_ok_and(|v| crate::monaco::hidden(&classes(&focus.field), &label(&focus.field), &v))
        {
            return Err(crate::monaco::HIDDEN);
        }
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
    let classes = classes(&focus.field);
    if crate::monaco::hidden(&classes, &label(&focus.field), &content) {
        return Err(crate::monaco::HIDDEN);
    }
    if crate::monaco::partial(&classes, &content) {
        return Err(crate::monaco::REFUSED);
    }
    validate_text(&content)?;
    let around = around(&focus.field, r);
    Ok(Snapshot {
        source: focus,
        span: r,
        content,
        around,
    })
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
    fn source(&self) -> Option<&Source> {
        Some(&self.source.app)
    }
    /// The field is still focused, or its app is still in front and reports no focus at all,
    /// as Chromium-based apps do while WheelAI's overlay has the keyboard (Windows checks the
    /// same way while the overlay is in front). Clicking another field, switching apps or
    /// editing the text still counts as changed, and `replace` waits for the field itself.
    fn current(&self) -> bool {
        let placed = match focus(&[], false) {
            Ok(f) => f == self.source,
            Err(_) => unfocused(self.source.pid),
        };
        placed
            && read(&self.source.field, self.span).is_ok_and(|v| plain(&v) == plain(&self.content))
    }
    fn replace(&self, value: &str) -> Check<Self> {
        validate_text(value)?;
        if !self.source.writable {
            return Err("This app doesn't allow edits");
        }
        // A click on the overlay, as on Undo, gives it the keyboard, and Chromium-based apps hide
        // their focus until it's back: hand it back first, as Windows does. The keyboard comes
        // back to the app a moment after the overlay lets it go.
        return_keys();
        let back = (0..20).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            focus(&[], false).is_ok_and(|f| f == self.source)
        });
        if !back || !self.current() {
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
                app: self.source.app.clone(),
            },
            span,
            content: value.into(),
        })
    }
}

pub fn dragging() -> bool {
    objc2_app_kit::NSEvent::pressedMouseButtons() != 0
}
/// Every app in the Applications folders, as (name, bundle ID), sorted by name, for picking apps
/// to keep WheelAI out of: `/Applications`, `/System/Applications` and `~/Applications`, and one
/// folder down in each (Utilities, or a maker's folder). Names are as Finder shows them, from the
/// bundle's folder name. Only each bundle's Info.plist is read; apps without a bundle ID, and
/// WheelAI itself, are left out.
pub fn installed_apps() -> Vec<crate::App> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let roots = [
        Some("/Applications".into()),
        Some("/System/Applications".into()),
        home.map(|h| h.join("Applications")),
    ];
    let mut apps = Vec::new();
    for root in roots.into_iter().flatten() {
        collect_apps(&root, 1, &mut apps)
    }
    apps.retain(|a| !a.id.is_empty() && !a.id.eq_ignore_ascii_case("app.WheelAI.WheelAI"));
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    apps.dedup_by(|a, b| a.id == b.id);
    apps
}
/// The `.app` bundles in `dir`, looking `depth` more folders down but never inside a bundle.
fn collect_apps(dir: &std::path::Path, depth: u8, out: &mut Vec<crate::App>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file) = path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        if let Some(name) = file.strip_suffix(".app") {
            if let Some(p) = path.to_str() {
                out.push(crate::App {
                    name: name.to_string(),
                    id: bundle_id(p),
                    path: p.to_string(),
                })
            }
        } else if depth > 0 && !file.starts_with('.') && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            collect_apps(&path, depth - 1, out)
        }
    }
}

/// The app's icon as Finder shows it (`NSWorkspace.iconForFile`), drawn `px` pixels square into
/// a bitmap, as straight-alpha RGBA rows from the top. `None` when AppKit can't make the bitmap.
pub fn app_icon(path: &str, px: u32) -> Option<Vec<u8>> {
    // Called off the main thread, which has no autorelease pool of its own.
    objc2::rc::autoreleasepool(|_| draw_icon(path, px))
}
fn draw_icon(path: &str, px: u32) -> Option<Vec<u8>> {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext,
        NSImageInterpolation, NSWorkspace,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    let n = px as isize;
    // 8-bit RGBA, premultiplied, rows packed: the layout a bitmap graphics context draws into.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            n,
            n,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            n * 4,
            32,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    context.setImageInterpolation(NSImageInterpolation::High);
    let size = px as f64;
    image.drawInRect_fromRect_operation_fraction(
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(size, size)),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(0., 0.)),
        NSCompositingOperation::SourceOver,
        1.,
    );
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let data = bitmap.bitmapData();
    let row = bitmap.bytesPerRow() as usize;
    if data.is_null() || row < px as usize * 4 {
        return None;
    }
    let mut rgba = Vec::with_capacity(px as usize * px as usize * 4);
    for y in 0..px as usize {
        let line = unsafe { std::slice::from_raw_parts(data.add(y * row), px as usize * 4) };
        for p in line.as_chunks::<4>().0 {
            // Undo the premultiplied alpha the context draws with.
            let a = p[3] as u32;
            let straight = |c: u8| {
                (c as u32 * 255 + a / 2)
                    .checked_div(a)
                    .map_or(0, |v| v.min(255) as u8)
            };
            rgba.extend([straight(p[0]), straight(p[1]), straight(p[2]), p[3]]);
        }
    }
    Some(rgba)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_apps_come_from_the_applications_folders() {
        let started = std::time::Instant::now();
        let apps = installed_apps();
        println!("{} apps in {:?}", apps.len(), started.elapsed());
        // Every Mac has Calculator, in /System/Applications.
        let calculator = apps
            .iter()
            .find(|a| a.name == "Calculator")
            .expect("Calculator");
        assert_eq!(calculator.id, "com.apple.calculator");
        // Its icon is drawn, mostly opaque in the middle.
        let icon = app_icon(&calculator.path, 64).expect("icon");
        assert_eq!(icon.len(), 64 * 64 * 4);
        assert!(icon[(32 * 64 + 32) * 4 + 3] > 200);
        let started = std::time::Instant::now();
        let drawn = apps
            .iter()
            .filter(|a| app_icon(&a.path, 64).is_some())
            .count();
        println!("{drawn} icons in {:?}", started.elapsed());
        // Sorted by name, one entry per bundle ID, and never WheelAI.
        assert!(
            apps.windows(2)
                .all(|w| w[0].name.to_lowercase() <= w[1].name.to_lowercase())
        );
        let ids: std::collections::HashSet<_> = apps.iter().map(|a| &a.id).collect();
        assert_eq!(ids.len(), apps.len());
        assert!(!apps.iter().any(|a| a.id == "app.WheelAI.WheelAI"));
    }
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
        assert!(
            t.source().is_some_and(|a| !a.name.is_empty()),
            "app not reported"
        );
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
