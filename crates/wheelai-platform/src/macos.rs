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

unsafe extern "C" {
    fn proc_pidpath(pid: i32, buffer: *mut std::ffi::c_void, size: u32) -> i32;
}
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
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
fn focus(excluded: &[String]) -> Check<Focus> {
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
    let field = attr(&root, "AXFocusedUIElement").map_err(|_| "Click into some text first")?;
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
    let writable = settable(&field, "AXSelectedText");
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
pub fn marker(excluded: &[String]) -> Check<Marker> {
    let focus = focus(excluded)?;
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
}
pub fn capture(excluded: &[String]) -> Check<Snapshot> {
    let Marker { focus, range: r } = marker(excluded)?;
    let content = read(&focus.field, r)?;
    validate_text(&content)?;
    Ok(Snapshot {
        source: focus,
        span: r,
        content,
    })
}
/// Text as apps store it back: some turn line breaks into `\r` or spaces into no-break spaces.
fn plain(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\u{a0}', " ")
}
/// Whether the field shows `value` at `span`, or anywhere when it cannot read by range.
fn shows(field: &CFType, span: CFRange, value: &str) -> bool {
    let value = plain(value);
    match read_at(field, span) {
        Ok(v) => plain(&v) == value,
        Err(_) => attr(field, "AXValue")
            .and_then(string)
            .is_ok_and(|v| plain(&v).contains(&value)),
    }
}
/// Reads `span` back until it shows `value`; some apps apply edits a moment later.
fn settled(field: &CFType, span: CFRange, value: &str) -> bool {
    for _ in 0..24 {
        if shows(field, span, value) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(25))
    }
    false
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn writable(&self) -> bool {
        self.source.writable
    }
    fn current(&self) -> bool {
        focus(&[]).is_ok_and(|f| f == self.source)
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
            if range(field) != Ok(self.span) || !self.current() {
                return Err("Text changed. Original kept.");
            }
        }
        set(field, "AXSelectedText", &CFString::new(value).as_CFType())?;
        let span = CFRange::init(self.span.location, value.encode_utf16().count() as isize);
        if !settled(field, span, value) {
            // Some apps accept the write and ignore it. Then the original is still there.
            return Err(if shows(field, self.span, &self.content) {
                "This app didn't take the edit"
            } else {
                "Edit uncertain. Check your text."
            });
        }
        Ok(Self {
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
    #[test]
    #[ignore = "Requires a dedicated foreground synthetic TextEdit document"]
    fn textedit() {
        let f = focus(&[]).unwrap();
        let field = &f.field;
        let original = "WheelAI synthetic draft 80761";
        let r = CFRange::init(0, original.len() as isize);
        assert_eq!(read_at(field, r).unwrap(), original);
        set(field, "AXSelectedTextRange", &range_value(r).unwrap()).unwrap();
        let t = wheelai_core::Transaction::begin(capture(&[]).unwrap()).unwrap();
        let start = std::time::Instant::now();
        let undo = t.apply("WheelAI sample 80761 👋", 8).unwrap();
        eprintln!("Apply {:?}", start.elapsed());
        undo.restore().unwrap();
        assert_eq!(read_at(field, r).unwrap(), original);
    }
}
