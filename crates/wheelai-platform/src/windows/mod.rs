//! Windows: UI Automation reads the selection, and a checked edit ladder writes the result
//! (docs/windows/native.md). Every check fails closed: when WheelAI can't verify the app, the
//! field or the text, it changes nothing.
mod apps;
mod clipboard;
mod system;
mod target;
mod text;
mod worker;
mod write;

pub use apps::{app_icon, installed_apps};
pub use system::{
    alert, cjk_input, idle, keyboard_layout, mouse_screen, open_settings, set_app_user_model_id,
    types_with, work_area,
};
pub use text::Marker;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicIsize, Ordering},
};
use std::time::{Duration, Instant};
use target::pid_of;
use wheelai_core::{Check, Edit, Rich, Selection, validate_text};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
                InternalGetWindowText, IsWindow, SetForegroundWindow, SetWindowLongPtrW,
                WS_EX_NOACTIVATE,
            },
        },
    },
    core::BOOL,
};

/// The titles of WheelAI's overlay windows, the wheel's and the bubble's (`bubble.rs` in the app).
const OVERLAYS: [&str; 2] = ["WheelAI actions", "WheelAI status"];

/// Windows needs no permission for UI Automation.
pub fn trusted() -> bool {
    true
}
pub fn request_trust() -> bool {
    true
}

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}
fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}
fn ours(h: HWND) -> bool {
    !h.is_invalid() && pid_of(h) == std::process::id()
}
fn alive(h: HWND) -> bool {
    !h.is_invalid() && unsafe { IsWindow(Some(h)) }.as_bool()
}
/// Which of `OVERLAYS` a window is.
fn which(h: HWND) -> Option<usize> {
    if !ours(h) {
        return None;
    }
    let mut buf = [0u16; 32];
    // Reads the title without sending a message, so it never waits on a window.
    let n = unsafe { InternalGetWindowText(h, &mut buf) };
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    OVERLAYS.iter().position(|o| *o == title)
}
fn is_overlay(h: HWND) -> bool {
    which(h).is_some()
}
/// The overlay windows, once Rune has made them.
static OVERLAY_HWNDS: [AtomicIsize; 2] = [const { AtomicIsize::new(0) }; 2];
fn overlays() -> [Option<HWND>; 2] {
    let cached = || {
        std::array::from_fn(|i| {
            let h = hwnd(OVERLAY_HWNDS[i].load(Ordering::Relaxed));
            (alive(h) && which(h) == Some(i)).then_some(h)
        })
    };
    let known: [Option<HWND>; 2] = cached();
    if known.iter().all(Option::is_some) {
        return known;
    }
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        if let Some(i) = which(h) {
            OVERLAY_HWNDS[i].store(h.0 as isize, Ordering::Relaxed)
        }
        true.into()
    }
    let _ = unsafe { EnumWindows(Some(each), LPARAM(0)) };
    cached()
}
/// Keeps clicks on an overlay from taking the foreground, and with it the caret, from the
/// person's app. Rune clears this style whenever it redraws an overlay the layered way.
fn calm() {
    for o in overlays().into_iter().flatten() {
        let ex = unsafe { GetWindowLongPtrW(o, GWL_EXSTYLE) };
        let no = WS_EX_NOACTIVATE.0 as isize;
        if ex != 0 && ex & no == 0 {
            unsafe { SetWindowLongPtrW(o, GWL_EXSTYLE, ex | no) };
        }
    }
}

/// The last window of another app seen in front, for when a click put the overlay there.
static LAST_FOREIGN: AtomicIsize = AtomicIsize::new(0);
/// The window to give the foreground back to when the wheel lets go of the keyboard.
static HANDBACK: AtomicIsize = AtomicIsize::new(0);
fn seen(fg: HWND) {
    if !fg.is_invalid() && !ours(fg) {
        LAST_FOREIGN.store(fg.0 as isize, Ordering::Relaxed)
    }
}
/// Called just before the overlay takes the keyboard: remembers who had it.
pub fn note_keys() {
    calm();
    let fg = foreground();
    seen(fg);
    if !fg.is_invalid() && !is_overlay(fg) {
        HANDBACK.store(fg.0 as isize, Ordering::Relaxed)
    }
}
/// Gives the foreground back to the window that had it before the wheel took the keyboard.
/// Rune's `release_keys` doesn't on Windows. Only while an overlay is in front, which is what
/// allows it.
pub fn return_keys() {
    calm();
    let back = hwnd(HANDBACK.load(Ordering::Relaxed));
    if is_overlay(foreground()) && alive(back) {
        unsafe {
            let _ = SetForegroundWindow(back);
        }
    }
}
/// If a click on the floating button put the overlay in front, gives the foreground back to the
/// app the selection is in, and waits a moment for it.
fn hand_back() {
    let fg = foreground();
    let back = hwnd(LAST_FOREIGN.load(Ordering::Relaxed));
    if !is_overlay(fg) || !alive(back) {
        return;
    }
    unsafe {
        let _ = SetForegroundWindow(back);
    }
    for _ in 0..8 {
        if foreground() == back {
            return;
        }
        std::thread::sleep(Duration::from_millis(25))
    }
}
/// Whether a mouse button is down, as while dragging out a selection.
pub fn dragging() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        .any(|k| (unsafe { GetAsyncKeyState(k.0 as i32) } as u16) & 0x8000 != 0)
}

/// The floating button's last look at the front app. It's refreshed in the background, so the
/// main thread never waits on another app.
struct Seen {
    at: Instant,
    fg: isize,
    excluded: Vec<String>,
    answer: Check<Marker>,
}
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
static LOOKING: AtomicBool = AtomicBool::new(false);
/// How long a look stays fresh.
const FRESH: Duration = Duration::from_millis(250);
fn look(excluded: &[String]) {
    if LOOKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let excluded = excluded.to_vec();
    let posted = worker::spawn(move |w| {
        let fg = foreground().0 as isize;
        let answer = text::marker(w, &excluded);
        if let Ok(mut s) = SEEN.lock() {
            *s = Some(Seen {
                at: Instant::now(),
                fg,
                excluded,
                answer,
            })
        }
        LOOKING.store(false, Ordering::Release);
    });
    if !posted {
        LOOKING.store(false, Ordering::Release)
    }
}
/// The selection in the front app, checked without waiting: for the floating button. While the
/// overlay itself is in front, the last look stands.
pub fn marker(excluded: &[String]) -> Check<Marker> {
    calm();
    let fg = foreground();
    seen(fg);
    let own = ours(fg);
    let (fresh, answer) = match SEEN.lock().ok().as_deref() {
        Some(Some(s)) if s.excluded == excluded && (own || s.fg == fg.0 as isize) => {
            (s.at.elapsed() < FRESH, s.answer.clone())
        }
        _ => (false, Err("Select some text first")),
    };
    if !fresh && !own {
        look(excluded)
    }
    answer
}

/// A captured selection. The UI Automation objects stay on the worker thread; this holds
/// their handle.
pub struct Snapshot {
    id: u64,
    content: String,
    writable: bool,
    src: isize,
    app: wheelai_core::Source,
}
impl Drop for Snapshot {
    fn drop(&mut self) {
        worker::forget(self.id)
    }
}
pub fn capture(excluded: &[String]) -> Check<Snapshot> {
    hand_back();
    let excluded = excluded.to_vec();
    let (id, content, writable, src, app) = worker::run(Duration::from_millis(2500), move |w| {
        text::capture(w, &excluded)
    })?;
    Ok(Snapshot {
        id,
        content,
        writable,
        src,
        app,
    })
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn writable(&self) -> bool {
        self.writable
    }
    fn source(&self) -> Option<&wheelai_core::Source> {
        Some(&self.app)
    }
    /// Checked every tick while the wheel is open or the AI works, so it waits briefly; an app
    /// slow to answer counts as changed.
    fn current(&self) -> bool {
        let (id, content) = (self.id, self.content.clone());
        worker::run(Duration::from_millis(250), move |w| {
            Ok(text::current(w, id, &content))
        })
        .unwrap_or(false)
    }
    fn replace(&self, value: &Edit) -> Check<Self> {
        self.put(&value.text, write::Payload::Edit(value.clone()))
    }
    fn restore(&self, original: &str) -> Check<Self> {
        self.put(original, write::Payload::Original(original.into()))
    }
    fn rich(&mut self) -> Option<Rich> {
        if worker::stuck() {
            return None;
        }
        self.front();
        let (id, content) = (self.id, self.content.clone());
        let gone = Arc::new(AtomicBool::new(false));
        let (rich, fits) = worker::run_until(Duration::from_secs(4), gone, move |w, gone| {
            Ok(write::rich(w, id, &content, gone))
        })
        .ok()??;
        // The answer is offered to copy instead when it can't go in.
        self.writable &= fits;
        Some(rich)
    }
}
impl Snapshot {
    /// While WheelAI is in front, it may hand the foreground back to the source.
    fn front(&self) {
        let src = hwnd(self.src);
        if ours(foreground()) && alive(src) {
            unsafe {
                let _ = SetForegroundWindow(src);
            }
        }
    }
    fn put(&self, text: &str, what: write::Payload) -> Check<Self> {
        validate_text(text)?;
        if !self.writable {
            return Err("This app doesn't allow edits");
        }
        if worker::stuck() {
            return Err(worker::BUSY);
        }
        self.front();
        let (id, content) = (self.id, self.content.clone());
        let gone = Arc::new(AtomicBool::new(false));
        // The longest an edit may take to show, in two pastes for Teams, and the checks around it.
        let wait = crate::patience(text, true) * 2 + Duration::from_secs(5);
        let edited = worker::run_until(wait, gone, move |w, gone| {
            write::replace(w, id, &content, &what, gone)
        });
        match edited {
            Ok((id, content)) => Ok(Self {
                id,
                content,
                writable: true,
                src: self.src,
                app: self.app.clone(),
            }),
            // The app stopped answering partway: the edit may or may not have happened.
            Err(worker::BUSY) => Err(crate::UNSURE),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DRAFT: &str = "WheelAI synthetic draft 80761";
    #[test]
    fn nothing_is_captured_from_wheelai_itself() {
        // The test runner has no overlay, so these must do nothing at all.
        note_keys();
        return_keys();
        assert!(trusted());
    }
    #[test]
    #[ignore = "Needs a text field in front with only the synthetic draft selected"]
    fn fixture_round_trip() {
        let s = capture(&[]).unwrap();
        assert_eq!(s.text(), DRAFT);
        assert!(s.current());
        let after = s.replace(&"WheelAI synthetic result 80761".into()).unwrap();
        assert!(after.current());
        let back = after.restore(DRAFT).unwrap();
        assert!(back.current());
    }
}
