//! The paste fallback for apps that accept an Accessibility edit and ignore it, as many
//! Chromium, Electron and web editors do. It presses the app's own Paste menu item (found by
//! its ⌘V shortcut, so any keyboard layout works) and never synthesizes keys. The user's
//! clipboard is put back once the edit is confirmed, unless they copied something meanwhile.
//!
//! Formatted text always goes this way, and is read the same way: by the app's own Copy.
use accessibility_sys::{AXUIElementCreateApplication, AXUIElementPerformAction};
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    boolean::CFBoolean,
    number::CFNumber,
    string::CFString,
};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardTypeHTML, NSPasteboardTypeRTF,
    NSPasteboardTypeString, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSCopying, NSData, NSString};
use std::time::Instant;
use wheelai_core::{Check, Edit};

use super::{answer, attr, element, owned};

const NO_PASTE: &str = "This app has no Paste command";

/// What a menu holds, or an error when the app isn't answering: there may be hundreds to ask.
fn children(obj: &CFType) -> Check<Vec<CFType>> {
    let list = match attr(obj, "AXChildren") {
        Err(answer::BUSY) => return Err(answer::BUSY),
        list => list.ok().and_then(|l| l.downcast::<CFArray>()),
    };
    Ok(list.map_or(vec![], |list| {
        list.iter()
            .filter(|v| !v.is_null())
            .map(|v| unsafe { CFType::wrap_under_get_rule(*v) })
            .collect()
    }))
}
/// The enabled menu item whose shortcut is ⌘ and `key` alone, such as Paste for `v`, in any
/// language.
pub(super) fn menu_item(pid: i32, key: &str) -> Check<CFType> {
    let root = owned(unsafe { AXUIElementCreateApplication(pid).cast() })?;
    let bar = attr(&root, "AXMenuBar").map_err(|e| match e {
        answer::BUSY => e,
        _ => NO_PASTE,
    })?;
    for title in children(&bar)? {
        for menu in children(&title)? {
            for item in children(&menu)? {
                if fits(&item, key)? {
                    return Ok(item);
                }
            }
        }
    }
    Err(NO_PASTE)
}
/// Whether a menu item is enabled and has this shortcut. Only the few with its letter are asked
/// the rest.
fn fits(item: &CFType, key: &str) -> Check<bool> {
    if !super::words(item, "AXMenuItemCmdChar")?.eq_ignore_ascii_case(key) {
        return Ok(false);
    }
    let mods = attr(item, "AXMenuItemCmdModifiers")
        .ok()
        .and_then(|v| v.downcast::<CFNumber>())
        .and_then(|n| n.to_i64());
    let on = || {
        attr(item, "AXEnabled")
            .ok()
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_none_or(bool::from)
    };
    Ok(mods == Some(0) && on())
}

/// Presses a menu item. An app too busy to answer may still act on it, so that counts as pressed.
pub(super) fn press(item: &CFType) -> bool {
    let Ok(e) = element(item) else { return false };
    let (name, asked) = (CFString::new("AXPress"), Instant::now());
    let error = unsafe { AXUIElementPerformAction(e, name.as_concrete_TypeRef()) };
    error == 0 || answer::timed_out(error, asked)
}

/// Office's pointers to a live copy inside its own app. They mean nothing once the clipboard has
/// changed hands, and Office apps then ignore the paste, though the data itself is all there.
fn live(kind: &NSString) -> bool {
    let kind = kind.to_string();
    kind.starts_with("com.microsoft.ole.source") || kind == "com.microsoft.DataObject"
}
/// Every item and type on a clipboard, as bytes.
pub(super) type Saved = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;
fn save(board: &NSPasteboard) -> Saved {
    let Some(items) = board.pasteboardItems() else {
        return vec![];
    };
    items
        .iter()
        .map(|item| {
            item.types()
                .iter()
                .filter(|t| !live(t))
                .filter_map(|t| item.dataForType(&t).map(|d| (t, d)))
                .collect()
        })
        .collect()
}
fn write(board: &NSPasteboard, items: Vec<Retained<NSPasteboardItem>>) {
    board.clearContents();
    if items.is_empty() {
        return;
    }
    let objects: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = items
        .into_iter()
        .map(ProtocolObject::from_retained)
        .collect();
    board.writeObjects(&NSArray::from_retained_slice(&objects));
}
fn items(saved: Saved) -> Vec<Retained<NSPasteboardItem>> {
    saved
        .into_iter()
        .map(|types| {
            let item = NSPasteboardItem::new();
            for (t, d) in types {
                item.setData_forType(&d, &t);
            }
            item
        })
        .collect()
}
/// What to paste over a selection.
pub(super) enum Payload<'a> {
    Edit(&'a Edit),
    /// Exactly what the app itself once copied.
    Copied(Saved),
}
impl Payload<'_> {
    fn items(self) -> Vec<Retained<NSPasteboardItem>> {
        let ours = match self {
            Payload::Copied(saved) => items(saved),
            Payload::Edit(edit) => {
                let item = NSPasteboardItem::new();
                if let Some(html) = &edit.html {
                    item.setString_forType(&NSString::from_str(html), unsafe {
                        NSPasteboardTypeHTML
                    });
                }
                item.setString_forType(&NSString::from_str(&edit.text), unsafe {
                    NSPasteboardTypeString
                });
                vec![item]
            }
        };
        // Clipboard managers skip transient and concealed items, so the result is not kept.
        let empty = NSData::new();
        for item in &ours {
            for marker in [
                "org.nspasteboard.TransientType",
                "org.nspasteboard.ConcealedType",
            ] {
                item.setData_forType(&empty, &NSString::from_str(marker));
            }
        }
        ours
    }
}

/// Pastes over the selection in `pid`'s focused field. `landed` waits for the field to show it;
/// `untouched` says whether the field still holds the original. The clipboard is put back unless
/// the paste could still be on its way, so a late one can never insert the user's own clipboard.
pub(super) fn paste(
    pid: i32,
    what: Payload,
    landed: impl Fn() -> bool,
    untouched: impl Fn() -> bool,
) -> Check<()> {
    let item = menu_item(pid, "v")?;
    let board = NSPasteboard::generalPasteboard();
    let saved = save(&board);
    write(&board, what.items());
    let count = board.changeCount();
    let pressed = press(&item);
    let done = pressed && landed();
    let ignored = pressed && !done && untouched();
    if !ignored && board.changeCount() == count {
        write(&board, items(saved))
    }
    if done {
        Ok(())
    } else if ignored || !pressed {
        Err(super::IGNORED)
    } else {
        Err(super::UNSURE)
    }
}

/// Whether Notes copied a checklist. Only its private format has the ticks: pasting `html` would
/// make them bullets, which it draws as discs, and a checklist as circles.
pub(super) fn checklist(copied: &Saved, html: &str) -> bool {
    let mut kinds = copied.iter().flatten().map(|(t, _)| t.to_string());
    kinds.any(|t| t == "com.apple.notes.richtext") && html.contains("list-style-type: circle")
}

/// What `pid`'s own Copy makes of its selection. The user's clipboard is put back at once.
pub(super) fn copy(pid: i32) -> Option<Saved> {
    let step = || std::thread::sleep(std::time::Duration::from_millis(10));
    let board = NSPasteboard::generalPasteboard();
    let saved = save(&board);
    let before = board.changeCount();
    // Cocoa apps may call Copy disabled, and ignore it, for most of a second after something is
    // selected.
    for _ in 0..6 {
        let pressed = match menu_item(pid, "c") {
            Err(answer::BUSY) => return None,
            item => item.is_ok_and(|item| press(&item)),
        };
        let mut count = before;
        for _ in 0..if pressed { 40 } else { 15 } {
            step();
            let now = board.changeCount();
            // Apps may clear the clipboard first and fill it a moment later.
            let filled = board.types().is_some_and(|t| !t.is_empty());
            if now != before && now == count && filled {
                let copied = save(&board);
                if board.changeCount() == count {
                    write(&board, items(saved))
                }
                return Some(copied);
            }
            count = now
        }
        if count != before {
            // Emptied and never filled.
            write(&board, items(saved));
            return None;
        }
    }
    None
}
/// `edit` as an app would have copied it.
pub(super) fn copied(edit: &Edit) -> Saved {
    let data = |kind: &NSString, s: &str| (kind.copy(), NSData::with_bytes(s.as_bytes()));
    let html = edit.html.as_deref();
    let html = html.map(|h| data(unsafe { NSPasteboardTypeHTML }, h));
    let text = data(unsafe { NSPasteboardTypeString }, &edit.text);
    vec![html.into_iter().chain([text]).collect()]
}
/// The formatted text in a copy, as HTML: the app's own, else made from its RTF, which is all
/// that Cocoa's text views give.
pub(super) fn html(copied: &Saved) -> Option<String> {
    let data = |kind: &NSString| {
        copied
            .iter()
            .flatten()
            .find(|(t, _)| **t == *kind)
            .map(|(_, d)| d)
    };
    if let Some(d) = data(unsafe { NSPasteboardTypeHTML }) {
        return String::from_utf8(d.to_vec()).ok();
    }
    from_rtf(data(unsafe { NSPasteboardTypeRTF })?)
}
fn from_rtf(rtf: &NSData) -> Option<String> {
    use objc2::{AllocAnyThread, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSAttributedString, NSDictionary, NSRange};
    let none = std::ptr::null_mut::<*mut AnyObject>();
    // AppKit's own reader and writer: each returns an object or nil.
    unsafe {
        let text: Option<Retained<NSAttributedString>> = msg_send![
            NSAttributedString::alloc(),
            initWithRTF: rtf,
            documentAttributes: none
        ];
        let text = text?;
        let kind = NSString::from_str("DocumentType");
        let html = NSString::from_str("NSHTML");
        let options = NSDictionary::from_slices(&[&*kind], &[&*html]);
        let data: Option<Retained<NSData>> = msg_send![
            &*text,
            dataFromRange: NSRange::new(0, text.length()),
            documentAttributes: &*options,
            error: none
        ];
        String::from_utf8(data?.to_vec()).ok()
    }
}
/// The clipboard's plain text, for tests.
#[cfg(test)]
pub(super) fn text(board: &NSPasteboard) -> Option<String> {
    board
        .stringForType(unsafe { NSPasteboardTypeString })
        .map(|s| s.to_string())
}
