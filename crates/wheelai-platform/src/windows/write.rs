//! Writing the result over a captured selection (docs/windows/native.md §6): `EM_REPLACESEL` for
//! classic edit windows, otherwise a guarded paste. Every write is checked first and read back
//! after: the new words must be there with the text either side untouched, however the app
//! chooses to space, number or quote them. Formatted text is copied and pasted, never sent.
use super::clipboard::{self, Saved};
use super::text::{around, in_page, read, reads, same_field, units};
use super::worker::{BUSY, Held, Rung, Worker};
use crate::{IGNORED, UNSURE, patience};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use wheelai_core::{Check, Edit, Rich, alike, landed, returned, same, untailed};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{
        Accessibility::*,
        Controls::EM_REPLACESEL,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_C,
            VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
        },
        WindowsAndMessaging::{
            GetForegroundWindow, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW,
        },
    },
};

const CHANGED: &str = "Text changed. Original kept.";
/// The longest field read whole around an edit.
const WHOLE: i32 = 100_000;
/// Marks WheelAI's own Ctrl+C and Ctrl+V, so nothing mistakes it for the person typing.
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
/// Whether the field has this selection. Browsers may stretch one that ends where a list's item
/// does over the next item's number.
fn selected(held: &Held) -> bool {
    let Some(s) = selection(held) else {
        return false;
    };
    if unsafe { s.Compare(&held.range) }.is_ok_and(|b| b.as_bool()) {
        return true;
    }
    let start = TextPatternRangeEndpoint_Start;
    let from = unsafe { s.CompareEndpoints(start, &held.range, start) };
    from == Ok(0)
        && read(&s, 20001)
            .zip(read(&held.range, 20001))
            .is_some_and(|(now, own)| now != untailed(&now) && untailed(&now) == own)
}
fn intact(w: &Worker, held: &Held, content: &str) -> bool {
    same_field(w, held) && selected(held) && reads(held, &held.range, content)
}

/// The whole field's text, unless it's too long to keep reading.
fn whole(held: &Held) -> Option<String> {
    let range = unsafe { held.pattern.DocumentRange() }.ok()?;
    read(&range, WHOLE + 1).filter(|t| units(t) <= WHOLE as usize)
}
/// An edit under way: what was there, how the field read, and what should be there now.
struct Change<'a> {
    content: &'a str,
    before: Option<String>,
    value: &'a str,
    /// The app's own words going back, so nothing may be added or missing.
    exact: bool,
    since: Instant,
}
/// Whether `range` holds the edit, with the text either side as it was.
fn holds(held: &Held, range: &IUIAutomationTextRange, c: &Change) -> bool {
    let Some(now) = read(range, 20001) else {
        return false;
    };
    let (before, after) = around(range);
    // An app may count what's either side differently once a list or a blank line is near.
    let near = |a: &str, b: &str| same(a, b) || alike(a, b);
    let fits = if c.exact {
        same(&now, c.value) || same(untailed(&now), untailed(c.value))
    } else {
        alike(&now, c.value)
    };
    fits && (same(c.content, c.value) || !same(&now, c.content))
        && near(&before, &held.before)
        && near(&after, &held.after)
}
/// The range now holding the edit, if the field shows it. The caret usually sits at its end;
/// apps count characters differently, so a few widths are tried.
fn found(held: &Held, c: &Change) -> Option<IUIAutomationTextRange> {
    let sel = selection(held)?;
    if same(c.content, c.value) && selected(held) && c.since.elapsed() < crate::UNSEEN {
        // Only its formatting changes, which the words can't show: the caret moving on does.
        return None;
    }
    if holds(held, &sel, c) {
        return Some(sel);
    }
    // From where the selection started to the caret.
    let grown = unsafe {
        held.range.Clone().ok().filter(|r| {
            r.MoveEndpointByRange(
                TextPatternRangeEndpoint_End,
                &sel,
                TextPatternRangeEndpoint_End,
            )
            .is_ok()
        })
    };
    if let Some(r) = grown.as_ref().filter(|r| holds(held, r, c)) {
        return Some(r.clone());
    }
    unsafe {
        for width in widths(c.value) {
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
            if moved && holds(held, &r, c) {
                return Some(r);
            }
        }
    }
    // The field as a whole shows it, even if no range reads as the edit alone.
    let shown = c
        .before
        .as_ref()
        .zip(whole(held))
        .is_some_and(|(was, now)| {
            let landed = if c.exact { returned } else { landed };
            landed(was, c.content, c.value, &now)
        });
    shown.then(|| grown.unwrap_or(sel))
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
/// Checks until the field shows the edit; some apps apply it a moment later.
fn settled(held: &Held, c: &Change, wait_for: Duration) -> Option<IUIAutomationTextRange> {
    let since = Instant::now();
    loop {
        if let Some(r) = found(held, c) {
            return Some(r);
        }
        if since.elapsed() >= wait_for {
            return None;
        }
        wait()
    }
}
/// Checks a moment after a paste showed that it stayed: some editors, VS Code among them,
/// finish a paste asynchronously and can still drop it.
fn kept(held: &Held, c: &Change) -> Option<IUIAutomationTextRange> {
    std::thread::sleep(Duration::from_millis(250));
    settled(held, c, Duration::from_millis(200))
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
/// Waits for the person to let go of Shift, Ctrl, Alt and Win.
fn keys_up() -> bool {
    for _ in 0..20 {
        if !modifiers() {
            return true;
        }
        wait()
    }
    !modifiers()
}
/// Presses Ctrl and `letter`, C or V, and nothing else. Returns how many of the four key events
/// went in.
fn ctrl(letter: VIRTUAL_KEY) -> u32 {
    let keys = [
        key(VK_CONTROL, false),
        key(letter, false),
        key(letter, true),
        key(VK_CONTROL, true),
    ];
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    if sent > 0 && sent < 4 {
        // Never leave a key down.
        let up = [key(letter, true), key(VK_CONTROL, true)];
        unsafe { SendInput(&up, size_of::<INPUT>() as i32) };
    }
    sent
}
/// What to put over a selection.
pub(super) enum Payload {
    Edit(Edit),
    /// The original's words, and its own copy when one was taken.
    Original(String),
}
/// What goes on the clipboard for one paste.
enum Staged<'a> {
    New(&'a str, Option<&'a str>),
    Copy(&'a Saved),
}
/// One guarded Ctrl+V. `ready` is the last moment to back out: everything must still be as it
/// was. `shown` waits for the field to show the paste. The clipboard is put back unless the paste
/// could still be on its way, which is when `intact` says nothing happened yet.
fn press<T>(
    what: Staged,
    gone: &AtomicBool,
    ready: impl Fn() -> bool,
    shown: impl Fn() -> Option<T>,
    intact: impl Fn() -> bool,
) -> Check<T> {
    if !keys_up() {
        return Err(IGNORED);
    }
    let saved = clipboard::save().ok_or(clipboard::UNKEPT)?;
    let before = clipboard::sequence();
    let staged = match what {
        Staged::Copy(copy) => clipboard::restore(copy).then(clipboard::sequence),
        Staged::New(text, html) => clipboard::put(&text.replace('\n', "\r\n"), html),
    };
    let Some(ours) = staged else {
        if clipboard::sequence() != before {
            clipboard::restore(&saved);
        }
        return Err(IGNORED);
    };
    let still = ready() && !modifiers();
    if !still || gone.load(Ordering::Acquire) {
        if clipboard::sequence() == ours {
            clipboard::restore(&saved);
        }
        return Err(if still { BUSY } else { CHANGED });
    }
    let pressed = ctrl(VK_V) >= 2;
    let done = if pressed { shown() } else { None };
    let ignored = pressed && done.is_none() && intact();
    if !ignored && clipboard::sequence() == ours {
        clipboard::restore(&saved);
    }
    match done {
        Some(r) => Ok(r),
        None if ignored || !pressed => Err(IGNORED),
        None => Err(UNSURE),
    }
}
/// Rung R3: the result goes on the clipboard and the app pastes it over the selection.
fn paste(
    w: &Worker,
    held: &Held,
    c: &Change,
    html: Option<&str>,
    copied: Option<&Saved>,
    gone: &AtomicBool,
) -> Check<IUIAutomationTextRange> {
    let what = || match copied {
        Some(copy) => Staged::Copy(copy),
        None => Staged::New(c.value, html),
    };
    let still = || intact(w, held, c.content);
    let formatted = html.is_some() || copied.is_some();
    let wait_for = patience(c.value, formatted);
    let shown = || settled(held, c, wait_for).and_then(|_| kept(held, c));
    if !formatted || !in_page(w, &held.element, crate::spreads_format) {
        return press(what(), gone, still, shown, still);
    }
    // Without a copy to put back, the selection is never emptied.
    let Some(copy) = held.copied.as_deref() else {
        return Err(IGNORED);
    };
    let caret = || selection(held).filter(|s| read(s, 1).is_some_and(|t| t.is_empty()));
    // An emptied field may show its hint, such as "Type a message", as selected text.
    let all = held.before.is_empty() && held.after.is_empty();
    let hint = || {
        let shown = selection(held).and_then(|s| read(&s, 20001));
        all && !reads(held, &held.range, c.content)
            && shown
                .zip(whole(held))
                .is_some_and(|(s, now)| !s.is_empty() && same(&s, &now) && !same(&s, c.content))
    };
    let nothing = Staged::New("", Some(crate::NOTHING));
    let emptied = || {
        let since = Instant::now();
        while since.elapsed() < wait_for {
            if caret().is_some() && !reads(held, &held.range, c.content) || hint() {
                return Some(());
            }
            wait()
        }
        None
    };
    press(nothing, gone, still, emptied, still)?;
    // From here the original is out of the field, so nothing stops the edit but the field going.
    let never = AtomicBool::new(false);
    let bare = whole(held);
    let ready = || same_field(w, held) && (hint() || caret().is_some() && whole(held) == bare);
    let done = press(what(), &never, ready, shown, || false);
    if done.is_ok() {
        return done;
    }
    let back = || {
        let since = Instant::now();
        while since.elapsed() < wait_for {
            let now = c.before.as_ref().zip(whole(held));
            if now.is_some_and(|(was, now)| same(was, &now)) {
                return Some(());
            }
            wait()
        }
        None
    };
    let known = bare.is_some() || hint();
    if known && press(Staged::Copy(copy), &never, ready, back, || false).is_ok() {
        return Err(IGNORED);
    }
    Err(UNSURE)
}

/// Waits for the held selection's app to be in front with it selected, still reading `content`.
fn ready(w: &Worker, held: &Held, content: &str) -> bool {
    // WheelAI handed the foreground back just before.
    for _ in 0..12 {
        if unsafe { GetForegroundWindow() } == held.src {
            break;
        }
        wait()
    }
    if !(same_field(w, held) && reads(held, &held.range, content)) {
        return false;
    }
    if !selected(held) {
        // Some apps drop the selection while another window is in front.
        let _ = unsafe { held.range.Select() };
        for _ in 0..20 {
            if selected(held) {
                break;
            }
            wait()
        }
    }
    intact(w, held, content)
}
/// The held selection's formatting, from the app's own Copy: Ctrl+C on exactly the captured
/// selection. The person's clipboard is put back at once. The flag says whether an edit can go in.
pub(super) fn rich(
    w: &mut Worker,
    id: u64,
    content: &str,
    gone: &AtomicBool,
) -> Option<(Rich, bool)> {
    let held = w.get(id).cloned()?;
    // Classic edit windows give no HTML, and code editors copy their colours.
    let classes = unsafe { held.element.CurrentClassName() }
        .map(|c| String::from_utf16_lossy(&c))
        .unwrap_or_default();
    if held.rung == Rung::Message || crate::monaco::editor(&classes) {
        return None;
    }
    if !ready(w, &held, content) || !keys_up() {
        return None;
    }
    let saved = clipboard::save()?;
    let before = clipboard::sequence();
    if gone.load(Ordering::Acquire) || !intact(w, &held, content) || ctrl(VK_C) < 2 {
        return None;
    }
    let mut last = before;
    for _ in 0..40 {
        wait();
        let now = clipboard::sequence();
        // Apps add one format after another: wait for them to finish.
        if now != before && now == last {
            break;
        }
        last = now
    }
    if last == before {
        return None;
    }
    let copied = clipboard::save();
    if clipboard::sequence() == last {
        clipboard::restore(&saved);
    }
    let copied = copied?;
    let mut rich = Rich::of(&copied.html()?, content)?;
    let whole = held.before.is_empty() && held.after.is_empty();
    let fits = whole || !rich.cuts_table();
    // More of the field follows, so an empty line at the copy's end is the next line's start.
    let copied = match !held.after.is_empty() && rich.trim() {
        true => Saved::of(&rich.original()),
        false => copied,
    };
    w.note_copy(id, Arc::new(copied));
    Some((rich, fits))
}

/// Replaces the held selection, which must still read `content`. Returns the held handle of the
/// result and how the app reads it, for Undo.
pub(super) fn replace(
    w: &mut Worker,
    id: u64,
    content: &str,
    what: &Payload,
    gone: &AtomicBool,
) -> Check<(u64, String)> {
    let held = w.get(id).cloned().ok_or(CHANGED)?;
    if !ready(w, &held, content) {
        return Err(CHANGED);
    }
    if gone.load(Ordering::Acquire) {
        return Err(BUSY);
    }
    let (value, html, copied) = match what {
        Payload::Edit(e) => (e.reads(), e.html.as_deref(), None),
        Payload::Original(text) => (text.as_str(), None, held.copied.as_deref()),
    };
    let change = Change {
        content,
        before: whole(&held),
        value,
        exact: copied.is_some(),
        since: Instant::now(),
    };
    let mut range = None;
    if held.rung == Rung::Message && html.is_none() {
        if message(&held, value) {
            range = settled(&held, &change, Duration::from_millis(600));
        }
        // Only when the edit visibly didn't happen is it safe to try a paste instead.
        if range.is_none() && !intact(w, &held, content) {
            return Err(UNSURE);
        }
    }
    let range = match range {
        Some(r) => r,
        None => paste(w, &held, &change, html, copied, gone)?,
    };
    // As the app shows it now, which is what Undo looks for.
    let now = read(&range, 20001).map_or_else(|| value.to_string(), |t| super::text::lines(&t));
    let (before, after) = around(&range);
    let id = w.keep(Held {
        range,
        before,
        after,
        ..held
    });
    Ok((id, now))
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
