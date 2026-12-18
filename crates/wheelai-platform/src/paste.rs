//! The paste fallback for apps that accept an Accessibility edit and ignore it, as many
//! Chromium, Electron and web editors do. It presses the app's own Paste menu item (found by
//! its ⌘V shortcut, so any keyboard layout works) and never synthesizes keys. The user's
//! clipboard is put back once the edit is confirmed, unless they copied something meanwhile.
use accessibility_sys::{AXUIElementCreateApplication, AXUIElementPerformAction};
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    boolean::CFBoolean,
    number::CFNumber,
    string::CFString,
};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};
use wheelai_core::Check;

use super::{attr, element, owned};

fn children(obj: &CFType) -> Vec<CFType> {
    let Ok(list) = attr(obj, "AXChildren") else {
        return vec![];
    };
    let Some(list) = list.downcast::<CFArray>() else {
        return vec![];
    };
    list.iter()
        .filter(|v| !v.is_null())
        .map(|v| unsafe { CFType::wrap_under_get_rule(*v) })
        .collect()
}
/// The enabled menu item whose shortcut is ⌘ and `key` alone, such as Paste for `v`, in any
/// language.
pub(super) fn menu_item(pid: i32, key: &str) -> Check<CFType> {
    let root = owned(unsafe { AXUIElementCreateApplication(pid).cast() })?;
    let bar = attr(&root, "AXMenuBar").map_err(|_| "This app has no Paste command")?;
    for menu in children(&bar).iter().flat_map(children) {
        for item in children(&menu) {
            let mods = attr(&item, "AXMenuItemCmdModifiers")
                .ok()
                .and_then(|v| v.downcast::<CFNumber>())
                .and_then(|n| n.to_i64());
            let on = attr(&item, "AXEnabled")
                .ok()
                .and_then(|v| v.downcast::<CFBoolean>())
                .is_none_or(bool::from);
            let shortcut = attr(&item, "AXMenuItemCmdChar")
                .ok()
                .and_then(|v| v.downcast::<CFString>())
                .map(|s| s.to_string());
            if shortcut.is_some_and(|k| k.eq_ignore_ascii_case(key)) && mods == Some(0) && on {
                return Ok(item);
            }
        }
    }
    Err("This app has no Paste command")
}

pub(super) fn press(item: &CFType) -> bool {
    element(item).is_ok_and(|e| unsafe {
        AXUIElementPerformAction(e, CFString::new("AXPress").as_concrete_TypeRef()) == 0
    })
}

type Saved = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;
/// Every item and type on the clipboard, to put back afterwards.
fn save(board: &NSPasteboard) -> Saved {
    let Some(items) = board.pasteboardItems() else {
        return vec![];
    };
    items
        .iter()
        .map(|item| {
            item.types()
                .iter()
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
fn restore(board: &NSPasteboard, saved: Saved) {
    let items = saved
        .into_iter()
        .map(|types| {
            let item = NSPasteboardItem::new();
            for (t, d) in types {
                item.setData_forType(&d, &t);
            }
            item
        })
        .collect();
    write(board, items)
}

/// Pastes `value` over the selection in `pid`'s focused field. `landed` reports whether the
/// field shows it; the clipboard is restored only after it does, so a late paste can never
/// insert the user's own clipboard instead.
pub fn paste(pid: i32, value: &str, landed: impl Fn() -> bool) -> Check<()> {
    let item = menu_item(pid, "v")?;
    let board = NSPasteboard::generalPasteboard();
    let saved = save(&board);
    let ours = NSPasteboardItem::new();
    ours.setString_forType(&NSString::from_str(value), unsafe {
        NSPasteboardTypeString
    });
    // Clipboard managers skip transient and concealed items, so the result is not kept.
    let empty = NSData::new();
    for marker in [
        "org.nspasteboard.TransientType",
        "org.nspasteboard.ConcealedType",
    ] {
        ours.setData_forType(&empty, &NSString::from_str(marker));
    }
    write(&board, vec![ours]);
    let count = board.changeCount();
    let pressed = press(&item);
    let done = pressed && landed();
    // After an unconfirmed press the app may still paste later: leave the result in place.
    if (done || !pressed) && board.changeCount() == count {
        restore(&board, saved)
    }
    if done {
        Ok(())
    } else if pressed {
        Err("Edit uncertain. The result is on the clipboard.")
    } else {
        Err("This app didn't take the edit")
    }
}
