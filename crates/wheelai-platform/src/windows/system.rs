//! Small questions for Windows itself: the keyboard layouts installed, what a chord types on
//! the current one, the screen's room for windows, and opening a page of the Settings app.
//! Also the process's taskbar identity and a plain message box for setup.
use crate::{Screen, Taken};
use windows::{
    Win32::{
        Foundation::POINT,
        Graphics::Gdi::{
            GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
            MONITORINFO, MonitorFromPoint,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        System::SystemInformation::GetTickCount,
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{
                GetKeyboardLayout, GetKeyboardLayoutList, GetLastInputInfo, HKL, LASTINPUTINFO,
                MAPVK_VK_TO_VSC, MapVirtualKeyExW, ToUnicodeEx, VK_CONTROL, VK_LCONTROL, VK_LSHIFT,
                VK_MENU, VK_RMENU, VK_SHIFT, VkKeyScanExW,
            },
            Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW},
            WindowsAndMessaging::{
                GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, MB_ICONERROR, MB_OK,
                MB_SETFOREGROUND, MessageBoxW, SW_SHOWNORMAL,
            },
        },
    },
    core::{HSTRING, w},
};

/// Chinese, Japanese and Korean, as primary language IDs.
const CJK: [usize; 3] = [0x04, 0x11, 0x12];

/// Whether a Chinese, Japanese or Korean input method is installed. Ctrl+Space switches them
/// on and off, so the first run offers another shortcut.
pub fn cjk_input() -> bool {
    let n = unsafe { GetKeyboardLayoutList(None) };
    if n <= 0 {
        return false;
    }
    let mut list = vec![HKL::default(); n as usize];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) }.max(0) as usize;
    list[..n.min(list.len())]
        .iter()
        .any(|h| CJK.contains(&(h.0 as usize & 0x3ff)))
}

/// How long since the keyboard or mouse was last used in this session.
pub fn idle() -> std::time::Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if !unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        return Default::default();
    }
    since(last.dwTime, unsafe { GetTickCount() })
}
/// From one tick count to a later one. The count starts over every 49.7 days, and the last
/// input can be stamped slightly ahead of now, which is no time at all rather than 49 days.
fn since(last: u32, now: u32) -> std::time::Duration {
    let ms = now.wrapping_sub(last) as i32;
    std::time::Duration::from_millis(ms.max(0) as u64)
}

/// The keyboard layout of the app in front, which is the one shortcuts are typed with.
pub fn keyboard_layout() -> isize {
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    unsafe { GetKeyboardLayout(thread) }.0 as isize
}

/// What `key` types with `ctrl`, `alt` and `shift` held on the current layout, where Ctrl+Alt is
/// AltGr on many keyboards (Ctrl+Alt+E types € on a German one). `None` when it types nothing.
pub fn types_with(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<char> {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let mut unit = [0u16; 2];
    let [unit] = c.encode_utf16(&mut unit) else {
        return None;
    };
    let hkl = HKL(keyboard_layout() as *mut _);
    let scan = unsafe { VkKeyScanExW(*unit, hkl) };
    if scan == -1 {
        return None;
    }
    let vk = (scan & 0xff) as u32;
    let mut state = [0u8; 256];
    state[vk as usize] = 0x80;
    for (on, keys) in [
        (ctrl, [VK_CONTROL, VK_LCONTROL]),
        (alt, [VK_MENU, VK_RMENU]),
        (shift, [VK_SHIFT, VK_LSHIFT]),
    ] {
        if on {
            for k in keys {
                state[k.0 as usize] = 0x80
            }
        }
    }
    let code = unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(hkl)) };
    let mut out = [0u16; 8];
    // 4: leave the keyboard's dead-key state alone (Windows 10 1607 and later).
    let n = unsafe { ToUnicodeEx(vk, code, &state, &mut out, 4, Some(hkl)) };
    if n != 1 {
        return None;
    }
    char::from_u32(out[0] as u32).filter(|c| !c.is_control())
}

/// A display's bounds and room for windows, in pixels, and its scale.
fn monitor(monitor: HMONITOR) -> Option<(MONITORINFO, f32)> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }
    let (mut dpi, mut _y) = (0u32, 0u32);
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut _y) }.ok()?;
    let scale = dpi as f32 / 96.;
    (scale > 0.).then_some((info, scale))
}

/// The primary display's room for windows, the taskbar left out, in points.
pub fn work_area() -> Option<(f32, f32)> {
    let primary = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let (info, scale) = monitor(primary)?;
    let r = info.rcWork;
    Some((
        (r.right - r.left) as f32 / scale,
        (r.bottom - r.top) as f32 / scale,
    ))
}

/// The screen the mouse is on, with what the taskbar and docked bars take of it.
pub fn mouse_screen() -> Option<Screen> {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at) }.ok()?;
    let (info, scale) = monitor(unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) })?;
    let (all, free) = (info.rcMonitor, info.rcWork);
    let points = |px: i32| px as f32 / scale;
    Some(Screen {
        mouse: (points(at.x - all.left), points(at.y - all.top)),
        size: (points(all.right - all.left), points(all.bottom - all.top)),
        origin: (all.left, all.top),
        taken: Taken {
            top: points(free.top - all.top),
            bottom: points(all.bottom - free.bottom),
        },
    })
}

/// Opens a page of the Settings app, such as `ms-settings:taskbar`. Only `ms-settings:` pages.
pub fn open_settings(page: &'static str) {
    let Some(name) = page.strip_prefix("ms-settings:") else {
        return;
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(page),
                None,
                None,
                SW_SHOWNORMAL,
            );
        }
        if com {
            unsafe { CoUninitialize() }
        }
    });
}

/// Names this process for the taskbar the way the Start menu shortcut names WheelAI, so the
/// window groups with that shortcut and a pin opens the installed app.
pub fn set_app_user_model_id(id: &str) {
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) };
}

/// A plain error message box, for setup, which has no window of its own.
pub fn alert(title: &str, text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ctrl_chords_and_odd_keys_type_nothing() {
        // On any layout Ctrl alone on a letter types a control code, which counts as nothing.
        assert_eq!(types_with("a", true, false, false), None);
        assert_eq!(types_with("ab", true, true, false), None);
        assert_eq!(types_with("", true, true, false), None);
        let _ = cjk_input();
    }
    #[test]
    fn time_since_the_last_input_never_runs_backwards() {
        assert_eq!(since(1000, 121_000).as_secs(), 120);
        // Across the count starting over, and for input stamped ahead of now.
        assert_eq!(since(u32::MAX - 999, 1000).as_secs(), 2);
        assert_eq!(since(1005, 1000).as_secs(), 0);
        assert!(idle() < std::time::Duration::from_secs(30 * 24 * 60 * 60));
    }
}
