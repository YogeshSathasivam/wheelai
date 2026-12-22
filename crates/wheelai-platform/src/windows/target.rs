//! Which app a window belongs to, and whether WheelAI may touch it: never itself, never an app
//! running as administrator (Windows keeps those out of reach), never a terminal and never an
//! app the person turned WheelAI off in.
use std::collections::HashMap;
use std::sync::Mutex;
use wheelai_core::Check;
use windows::{
    Win32::{
        Foundation::{APPMODEL_ERROR_NO_PACKAGE, CloseHandle, HANDLE, HWND},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        Storage::{
            FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
            Packaging::Appx::GetPackageFamilyName,
        },
        System::Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId},
    },
    core::{HSTRING, PWSTR},
};

pub(super) const ELEVATED: &str = "WheelAI can't reach apps running as administrator";
pub(super) const OFF: &str = "WheelAI is off in this app";

/// What an app is called: the name people know, its package family (Store apps) and its
/// executable's file name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Names {
    pub display: String,
    pub family: String,
    pub exe: String,
}
impl Names {
    /// The app as the Insights page keeps it: by package family for a Store app, else by its
    /// executable in lower case, the ids exclusions keep; named as Task Manager names it.
    pub fn source(&self) -> wheelai_core::Source {
        let id = if self.family.is_empty() {
            self.exe.to_lowercase()
        } else {
            self.family.clone()
        };
        let stem = self.exe.strip_suffix(".exe").unwrap_or(&self.exe);
        let name = if self.display.is_empty() {
            stem
        } else {
            &self.display
        };
        wheelai_core::Source::new(&id, name)
    }
    /// Whether an exclusion entry names this app. Entries keep the app picker's ID (a package
    /// family or an executable name) or whatever was typed: a name, with or without `.exe`.
    pub fn excluded(&self, excluded: &[String]) -> bool {
        let stem = self.exe.strip_suffix(".exe").unwrap_or(&self.exe);
        excluded.iter().any(|e| {
            let e = e.trim();
            !e.is_empty()
                && [&self.display, &self.family, &self.exe, stem]
                    .iter()
                    .any(|v| !v.is_empty() && v.eq_ignore_ascii_case(e))
        })
    }
}

pub(super) fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}
pub(super) fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn open(pid: u32) -> Option<Process> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Process)
}
/// Whether the process runs elevated. A token that can't be read counts as elevated: that is
/// what keeps it from WheelAI.
fn elevated(process: HANDLE) -> bool {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.is_err() {
        return true;
    }
    let token = Process(token);
    let mut info = TOKEN_ELEVATION::default();
    let mut len = 0;
    let read = unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&mut info as *mut TOKEN_ELEVATION).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
    };
    read.is_err() || info.TokenIsElevated != 0
}
fn own_elevated() -> bool {
    static OWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OWN.get_or_init(|| elevated(unsafe { GetCurrentProcess() }))
}
fn image(process: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;
    String::from_utf16(&buf[..len as usize]).ok()
}
fn family(process: HANDLE) -> String {
    let mut len = 0u32;
    let first = unsafe { GetPackageFamilyName(process, &mut len, None) };
    if first == APPMODEL_ERROR_NO_PACKAGE || len == 0 || len > 1024 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize];
    if unsafe { GetPackageFamilyName(process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) }.is_ok() {
        String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)])
    } else {
        String::new()
    }
}
/// The name an executable gives itself (its version resource's FileDescription), as Task
/// Manager shows it; the file name without `.exe` when it has none.
pub(super) fn description(path: &str) -> String {
    let stem = || {
        let file = path.rsplit('\\').next().unwrap_or(path);
        file.strip_suffix(".exe")
            .or_else(|| file.strip_suffix(".EXE"))
            .unwrap_or(file)
            .to_string()
    };
    let wide = HSTRING::from(path);
    let size = unsafe { GetFileVersionInfoSizeW(&wide, None) };
    if size == 0 || size > 4 << 20 {
        return stem();
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(&wide, None, size, data.as_mut_ptr().cast()) }.is_err() {
        return stem();
    }
    let query = |key: &str| -> Option<(*const u8, usize)> {
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        let ok = unsafe {
            VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(key),
                &mut ptr,
                &mut len,
            )
        };
        (ok.as_bool() && !ptr.is_null() && len > 0).then_some((ptr as *const u8, len as usize))
    };
    let Some((ptr, len)) = query("\\VarFileInfo\\Translation") else {
        return stem();
    };
    if len < 4 {
        return stem();
    }
    // SAFETY: VerQueryValueW points into `data`, which outlives these reads.
    let (lang, page) = unsafe {
        (
            ptr.cast::<u16>().read_unaligned(),
            ptr.add(2).cast::<u16>().read_unaligned(),
        )
    };
    let key = format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription");
    let Some((ptr, len)) = query(&key) else {
        return stem();
    };
    // SAFETY: as above; `len` counts UTF-16 units including the terminator.
    let units = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), len) };
    let name = String::from_utf16_lossy(units)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if name.is_empty() { stem() } else { name }
}

/// Descriptions by executable path, so the floating button's checks don't read files.
static DESCRIBED: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
fn describe(path: &str) -> String {
    if let Some(name) = DESCRIBED
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.get(path).cloned()))
    {
        return name;
    }
    let name = description(path);
    if let Ok(mut m) = DESCRIBED.lock() {
        let m = m.get_or_insert_with(HashMap::new);
        if m.len() >= 64 {
            m.clear();
        }
        m.insert(path.to_string(), name.clone());
    }
    name
}

/// The names of the app running as `pid`, after checking WheelAI may reach it at all.
pub(super) fn reach(pid: u32) -> Check<Names> {
    if pid == std::process::id() {
        return Err("Select text in another app");
    }
    let process = open(pid).ok_or(ELEVATED)?;
    if !own_elevated() && elevated(process.0) {
        return Err(ELEVATED);
    }
    let path = image(process.0).ok_or("Cannot verify source")?;
    let exe = path.rsplit('\\').next().unwrap_or_default().to_string();
    Ok(Names {
        display: describe(&path),
        family: family(process.0),
        exe,
    })
}
/// Refuses an app WheelAI must not edit: a terminal (by executable or window class) or one
/// the exclusions name.
pub(super) fn allowed(names: &Names, class: &str, excluded: &[String]) -> Check<()> {
    if crate::terminals::is_terminal(&[&names.exe, class]) {
        return Err(crate::terminals::REFUSED);
    }
    if names.excluded(excluded) {
        return Err(OFF);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names() -> Names {
        Names {
            display: "Google Chrome".into(),
            family: String::new(),
            exe: "chrome.exe".into(),
        }
    }
    #[test]
    fn exclusions_match_any_name_whatever_the_case() {
        let n = names();
        assert!(n.excluded(&["chrome.exe".into()]));
        assert!(n.excluded(&[" Chrome ".into()]));
        assert!(n.excluded(&["google chrome".into()]));
        assert!(!n.excluded(&["".into(), "Edge".into()]));
        let store = Names {
            display: "Notepad".into(),
            family: "Microsoft.WindowsNotepad_8wekyb3d8bbwe".into(),
            exe: "Notepad.exe".into(),
        };
        assert!(store.excluded(&["microsoft.windowsnotepad_8wekyb3d8bbwe".into()]));
    }
    #[test]
    fn usage_keeps_apps_by_the_ids_exclusions_use() {
        let chrome = names().source();
        assert_eq!(
            (chrome.id.as_str(), chrome.name.as_str()),
            ("chrome.exe", "Google Chrome")
        );
        let store = Names {
            display: String::new(),
            family: "Microsoft.WindowsNotepad_8wekyb3d8bbwe".into(),
            exe: "Notepad.exe".into(),
        }
        .source();
        assert_eq!(store.id, "Microsoft.WindowsNotepad_8wekyb3d8bbwe");
        assert_eq!(store.name, "Notepad");
    }
    #[test]
    fn terminals_are_refused_before_exclusions() {
        let shell = Names {
            exe: "WindowsTerminal.exe".into(),
            ..Default::default()
        };
        assert_eq!(allowed(&shell, "", &[]), Err(crate::terminals::REFUSED));
        assert_eq!(
            allowed(&names(), "CASCADIA_HOSTING_WINDOW_CLASS", &[]),
            Err(crate::terminals::REFUSED)
        );
        assert_eq!(
            allowed(&names(), "Chrome_WidgetWin_1", &["chrome".into()]),
            Err(OFF)
        );
        assert_eq!(allowed(&names(), "Chrome_WidgetWin_1", &[]), Ok(()));
    }
    #[test]
    fn wheelai_and_unknown_processes_are_refused() {
        assert_eq!(reach(std::process::id()), Err("Select text in another app"));
        // PID 0 is the idle process, which can't be opened.
        assert!(reach(0).is_err());
    }
    #[test]
    fn descriptions_come_from_the_version_resource() {
        let notepad = r"C:\Windows\System32\notepad.exe";
        if std::path::Path::new(notepad).exists() {
            assert!(!description(notepad).is_empty());
        }
        assert_eq!(description(r"C:\nowhere\Some App.exe"), "Some App");
    }
}
