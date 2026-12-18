//! Windows UIA feasibility probe. No clipboard or synthetic keyboard fallback.
use wheelai_core::{Check, Selection};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{Com::*, Threading::*},
        UI::Accessibility::*,
    },
    core::PWSTR,
};

const UNVERIFIED: &str = "Windows editing requires native compatibility testing";

pub fn trusted() -> bool {
    false
}
pub fn request_trust() -> bool {
    false
}
pub fn return_keys() {}
pub fn dragging() -> bool {
    false
}
#[derive(PartialEq)]
pub struct Marker;
pub fn marker(_excluded: &[String]) -> Check<Marker> {
    Err(UNVERIFIED)
}
pub struct Snapshot {
    content: String,
}
pub fn capture(_excluded: &[String]) -> Check<Snapshot> {
    Err(UNVERIFIED)
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn current(&self) -> bool {
        false
    }
    fn replace(&self, _: &str) -> Check<Self> {
        Err(UNVERIFIED)
    }
}

/// Must run on a dedicated MTA thread against the synthetic Notepad fixture only.
pub fn verify_notepad_sample() -> Check<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| "COM unavailable")?;
        let result = inspect_fixture();
        CoUninitialize();
        result
    }
}
fn inspect_fixture() -> Check<()> {
    // SAFETY: MTA initialized by caller. No COM references escape this function.
    unsafe {
        let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| "UI Automation unavailable")?;
        let field = client.GetFocusedElement().map_err(|_| UNVERIFIED)?;
        if !field.CurrentHasKeyboardFocus().is_ok_and(|v| v.as_bool())
            || !field.CurrentIsPassword().is_ok_and(|v| !v.as_bool())
        {
            return Err(UNVERIFIED);
        }
        let pid = field.CurrentProcessId().map_err(|_| UNVERIFIED)?;
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid as u32)
            .map_err(|_| UNVERIFIED)?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.map_err(|_| UNVERIFIED)?;
        let path = String::from_utf16(&buf[..len as usize])
            .map_err(|_| UNVERIFIED)?
            .to_lowercase();
        if !(path == r"c:\windows\system32\notepad.exe"
            || path.starts_with(r"c:\program files\windowsapps\microsoft.windowsnotepad_")
                && path.ends_with(r"\notepad\notepad.exe"))
        {
            return Err(UNVERIFIED);
        }
        let text: IUIAutomationTextPattern = field
            .GetCurrentPatternAs(UIA_TextPatternId)
            .map_err(|_| UNVERIFIED)?;
        let ranges = text.GetSelection().map_err(|_| UNVERIFIED)?;
        if ranges.Length().ok() != Some(1) {
            return Err(UNVERIFIED);
        }
        let range = ranges.GetElement(0).map_err(|_| UNVERIFIED)?;
        if range
            .GetText(64)
            .map_err(|_| UNVERIFIED)?
            .display()
            .to_string()
            != "WheelAI synthetic draft 80761"
        {
            return Err("Select the exact fixture");
        }
        Ok(())
    }
}
/// Installed apps to choose from for exclusions; Windows has no list yet, so they are typed.
pub fn installed_apps() -> Vec<crate::App> {
    Vec::new()
}
/// App icons come with the app list.
pub fn app_icon(_path: &str, _px: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Requires Notepad with only the synthetic fixture selected"]
    fn notepad() {
        std::thread::spawn(super::verify_notepad_sample)
            .join()
            .unwrap()
            .unwrap()
    }
}
