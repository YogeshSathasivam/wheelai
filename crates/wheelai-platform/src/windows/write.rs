//! Writing the result over a captured selection (docs/windows/native.md §6): `EM_REPLACESEL` for
//! classic edit windows, otherwise a guarded paste. Every write is checked first and read back
//! after; anything unexpected keeps the original or says the edit is uncertain.
use super::clipboard;
use super::text::{reads, same_field, units};
use super::worker::{BUSY, Held, Rung, Worker};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use wheelai_core::Check;
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{
        Accessibility::*,
        Controls::EM_REPLACESEL,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL,
            VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
        },
        WindowsAndMessaging::{
            GetForegroundWindow, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW,
        },
    },
};

const CHANGED: &str = "Text changed. Original kept.";
const UNCERTAIN: &str = "Edit uncertain. Check your text.";
/// Marks WheelAI's own Ctrl+V, so nothing mistakes it for the person typing.
pub const INJECTED: usize = 0x5748_4149;

fn wait() {
    std::thread::sleep(Duration::from_millis(25))
}
fn selection(held: &Held) -> Option<IUIAutomationTextRange> {
    let ranges = unsafe { held.pattern.GetSelection() }.ok()?;
    if unsafe { ranges.Length() }.ok()? != 1 {
        return None;
    }
    unsafe { ranges.GetElement(0) }.ok()
}
/// Whether the field's selection is exactly the held range.
fn selected(held: &Held) -> bool {
    selection(held).is_some_and(|s| unsafe { s.Compare(&held.range) }.is_ok_and(|b| b.as_bool()))
}
/// Whether the captured selection is still there, unchanged, focused and selected.
fn intact(w: &Worker, held: &Held, content: &str) -> bool {
    same_field(w, held) && selected(held) && reads(held, &held.range, content)
}

/// The range now holding `value` between the captured context, if the field shows it. The caret
/// usually sits at its end; apps count characters differently, so a few widths are tried.
fn landed(held: &Held, value: &str) -> Option<IUIAutomationTextRange> {
    let sel = selection(held)?;
    if reads(held, &sel, value) {
        return Some(sel);
    }
    unsafe {
        // From where the selection started to the caret.
        if let Ok(r) = held.range.Clone()
            && r.MoveEndpointByRange(
                TextPatternRangeEndpoint_End,
                &sel,
                TextPatternRangeEndpoint_End,
            )
            .is_ok()
            && reads(held, &r, value)
        {
            return Some(r);
        }
        for width in widths(value) {
            let Ok(r) = sel.Clone() else { continue };
            let moved = r
                .MoveEndpointByRange(
                    TextPatternRangeEndpoint_Start,
                    &sel,
                    TextPatternRangeEndpoint_End,
                )
                .is_ok()
                && r.MoveEndpointByUnit(
                    TextPatternRangeEndpoint_Start,
                    TextUnit_Character,
                    -(width.min(40000) as i32),
                )
                .is_ok();
            if moved && reads(held, &r, value) {
                return Some(r);
            }
        }
    }
    None
}
/// The widths `value` may have in a field, most likely first: UTF-16 units or characters, each
/// with or without a line break counted as two.
fn widths(value: &str) -> Vec<usize> {
    let (n, c) = (units(value), value.chars().count());
    let breaks = value.matches('\n').count();
    let mut out = Vec::with_capacity(4);
    for w in [n, n + breaks, c, c + breaks] {
        if !out.contains(&w) {
            out.push(w)
        }
    }
    out
}
/// Checks until the field shows `value`; some apps apply edits a moment later.
fn settled(held: &Held, value: &str, tries: u32) -> Option<IUIAutomationTextRange> {
    for _ in 0..tries {
        if let Some(r) = landed(held, value) {
            return Some(r);
        }
        wait()
    }
    None
}
/// Checks a moment after a paste showed that it stayed: some editors, VS Code among them,
/// finish a paste asynchronously and can still drop it.
fn kept(held: &Held, value: &str) -> Option<IUIAutomationTextRange> {
    std::thread::sleep(Duration::from_millis(250));
    settled(held, value, 8)
}

/// Rung R1: the edit window replaces its own selection, as an undoable edit.
fn message(held: &Held, value: &str) -> bool {
    let wide: Vec<u16> = value
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut answer = 0usize;
    let sent = unsafe {
        SendMessageTimeoutW(
            held.window,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(wide.as_ptr() as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            1000,
            Some(&mut answer),
        )
    };
    sent.0 != 0
}

fn held_down(vk: VIRTUAL_KEY) -> bool {
    (unsafe { GetAsyncKeyState(vk.0 as i32) } as u16) & 0x8000 != 0
}
fn modifiers() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(held_down)
}
fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: INJECTED,
            },
        },
    }
}
/// Presses Ctrl+V, and nothing else. Returns how many of the four key events went in.
fn ctrl_v() -> u32 {
    let keys = [
        key(VK_CONTROL, false),
        key(VK_V, false),
        key(VK_V, true),
        key(VK_CONTROL, true),
    ];
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    if sent > 0 && sent < 4 {
        // Never leave a key down.
        let up = [key(VK_V, true), key(VK_CONTROL, true)];
        unsafe { SendInput(&up, size_of::<INPUT>() as i32) };
    }
    sent
}
/// Rung R3: the result goes on the clipboard and the app pastes it over the selection. The
/// clipboard is put back once the field shows the result, unless something else was copied.
fn paste(
    w: &Worker,
    held: &Held,
    content: &str,
    value: &str,
    gone: &AtomicBool,
) -> Check<IUIAutomationTextRange> {
    let mut tries = 0;
    while modifiers() {
        if tries >= 20 {
            return Err(UNCERTAIN);
        }
        tries += 1;
        wait()
    }
    let saved = clipboard::save().ok_or(clipboard::UNKEPT)?;
    let before = clipboard::sequence();
    let Some(ours) = clipboard::put(&value.replace('\n', "\r\n")) else {
        if clipboard::sequence() != before {
            clipboard::restore(&saved);
        }
        return Err("This app didn't take the edit");
    };
    // The last moment to back out: everything must still be as it was.
    let still = intact(w, held, content) && !modifiers();
    if !still || gone.load(Ordering::Acquire) {
        if clipboard::sequence() == ours {
            clipboard::restore(&saved);
        }
        return Err(if still { BUSY } else { CHANGED });
    }
    let pressed = ctrl_v() >= 2;
    let done = if pressed {
        settled(held, value, 60).and_then(|_| kept(held, value))
    } else {
        None
    };
    // After an unconfirmed paste the app may still paste later: leave the result in place.
    if (done.is_some() || !pressed) && clipboard::sequence() == ours {
        clipboard::restore(&saved);
    }
    match done {
        Some(r) => Ok(r),
        None if pressed => Err("Edit uncertain. The result is on the clipboard."),
        None => Err("This app didn't take the edit"),
    }
}

/// Replaces the held selection, which must still read `content`, with `value`. Returns the held
/// handle of the result, for Undo.
pub(super) fn replace(
    w: &mut Worker,
    id: u64,
    content: &str,
    value: &str,
    gone: &AtomicBool,
) -> Check<u64> {
    let held = w.get(id).cloned().ok_or(CHANGED)?;
    // WheelAI handed the foreground back just before.
    for _ in 0..12 {
        if unsafe { GetForegroundWindow() } == held.src {
            break;
        }
        wait()
    }
    if !(same_field(w, &held) && reads(&held, &held.range, content)) {
        return Err(CHANGED);
    }
    if !selected(&held) {
        // Some apps drop the selection while another window is in front.
        let _ = unsafe { held.range.Select() };
        for _ in 0..20 {
            if selected(&held) {
                break;
            }
            wait()
        }
        if !intact(w, &held, content) {
            return Err(CHANGED);
        }
    }
    if gone.load(Ordering::Acquire) {
        return Err(BUSY);
    }
    let mut range = None;
    if held.rung == Rung::Message {
        if message(&held, value) {
            range = settled(&held, value, 24);
        }
        // Only when the edit visibly didn't happen is it safe to try a paste instead.
        if range.is_none() && !intact(w, &held, content) {
            return Err(UNCERTAIN);
        }
    }
    let range = match range {
        Some(r) => r,
        None => paste(w, &held, content, value, gone)?,
    };
    Ok(w.keep(Held { range, ..held }))
}

#[cfg(test)]
mod tests {
    use super::widths;
    #[test]
    fn read_back_tries_each_way_of_counting_once() {
        assert_eq!(widths("plain"), [5]);
        assert_eq!(widths("a\nb"), [3, 4]);
        // An emoji is two UTF-16 units but one character.
        assert_eq!(widths("🙂\nb"), [4, 5, 3]);
    }
}
