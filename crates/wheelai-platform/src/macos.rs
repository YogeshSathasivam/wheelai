//! AX objects stay on their owning thread. Read only a verified TextEdit selection.
use accessibility_sys::*;
use core_foundation::{
    base::{CFRange, CFType, CFTypeRef, TCFType},
    string::CFString,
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
    window: CFType,
}
fn focus(excluded: &[String]) -> Check<Focus> {
    if !trusted() {
        return Err("Allow Accessibility in System Settings");
    }
    let front = objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .ok_or("Missing front application")?;
    let app = owned(unsafe { AXUIElementCreateApplication(front.processIdentifier()).cast() })?;
    let field = attr(&app, "AXFocusedUIElement")?;
    let mut pid = 0;
    let mut buf = [0u8; 4096];
    if unsafe { AXUIElementGetPid(element(&field)?, &mut pid) } != 0
        || unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), 4096) } <= 0
    {
        return Err("Cannot verify source");
    }
    let path = std::ffi::CStr::from_bytes_until_nul(&buf).map_err(|_| "Unknown source")?;
    if path.to_bytes() != b"/System/Applications/TextEdit.app/Contents/MacOS/TextEdit"
        || excluded.iter().any(|e| {
            ["com.apple.TextEdit", "TextEdit", "TextEdit.app"]
                .iter()
                .any(|s| s.eq_ignore_ascii_case(e))
        })
    {
        return Err("App excluded or unverified");
    }
    if string(attr(&field, "AXRole")?)? != "AXTextArea"
        || attr(&field, "AXSubrole").is_ok_and(|v| string(v).as_deref() != Ok("AXStandardTextArea"))
    {
        return Err("Unsupported control");
    }
    for name in ["AXSelectedText", "AXSelectedTextRange"] {
        let mut yes = 0;
        if unsafe {
            AXUIElementIsAttributeSettable(
                element(&field)?,
                CFString::new(name).as_concrete_TypeRef(),
                &mut yes,
            )
        } != 0
            || yes == 0
        {
            return Err("Read-only control");
        }
    }
    let window = attr(&field, "AXWindow")?;
    element(&window)?;
    Ok(Focus { pid, field, window })
}
#[derive(PartialEq)]
pub struct Marker {
    focus: Focus,
    range: CFRange,
}
pub fn marker(excluded: &[String]) -> Check<Marker> {
    let focus = focus(excluded)?;
    let r = range(&focus.field)?;
    if !(1..=20000).contains(&r.length) {
        return Err("Select a shorter, nonempty passage");
    }
    Ok(Marker { focus, range: r })
}

pub struct Snapshot {
    source: Focus,
    span: CFRange,
    expected: CFRange,
    content: String,
}
pub fn capture(excluded: &[String]) -> Check<Snapshot> {
    let Marker { focus, range: r } = marker(excluded)?;
    let content = read_at(&focus.field, r)?;
    validate_text(&content)?;
    let snap = Snapshot {
        source: focus,
        span: r,
        expected: r,
        content,
    };
    if !snap.current() {
        return Err("Selection changed");
    }
    Ok(snap)
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn current(&self) -> bool {
        focus(&[]).is_ok_and(|f| f == self.source)
            && range(&self.source.field) == Ok(self.expected)
            && read_at(&self.source.field, self.span).as_ref() == Ok(&self.content)
    }
    fn replace(&self, value: &str) -> Check<Self> {
        validate_text(value)?;
        if !self.current() {
            return Err("Selection changed");
        }
        let field = &self.source.field;
        if self.span != self.expected {
            set(field, "AXSelectedTextRange", &range_value(self.span)?)?
        }
        let now = capture(&[])?;
        if now.source != self.source || now.span != self.span || now.content != self.content {
            return Err("Draft changed");
        }
        let text = CFString::new(value).as_CFType();
        if !now.current() {
            return Err("Focus changed");
        }
        set(field, "AXSelectedText", &text)?;
        let span = CFRange::init(self.span.location, value.encode_utf16().count() as isize);
        let expected = range(field)?;
        if expected != span && expected != CFRange::init(span.location + span.length, 0) {
            return Err("Check the draft. Unexpected caret position.");
        }
        let after = Self {
            source: now.source,
            span,
            expected,
            content: value.into(),
        };
        if !after.current() {
            return Err("Edit uncertain. Check your draft.");
        }
        Ok(after)
    }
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
pub fn dragging() -> bool {
    objc2_app_kit::NSEvent::pressedMouseButtons() != 0
}
