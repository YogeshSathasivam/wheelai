//! The clipboard for the paste rung (docs/windows/native.md §6.3). The person's clipboard is
//! saved first and put back once the edit is confirmed, unless they copied something meanwhile.
//! When it holds something that can't be put back exactly, nothing is pasted at all.
use std::time::Duration;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL},
        Graphics::Gdi::{DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
                GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
                SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
    },
    core::w,
};

pub(super) const UNKEPT: &str = "Your clipboard can't be kept. Copy the result instead.";
/// The most the saved clipboard may hold.
const LIMIT: usize = 64 << 20;
const UNICODE_TEXT: u32 = 13;
const ENHMETAFILE: u32 = 14;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Memory: text, images, files, and the formats apps register.
    Bytes,
    /// An enhanced metafile, kept as its bits.
    Metafile,
}
/// The formats to keep and how, or `None` when one of them can't be put back as it was.
/// Formats Windows makes from others (ANSI text from Unicode text, a bitmap from a DIB) are left
/// for it to make again.
fn plan(formats: &[u32]) -> Option<Vec<(u32, Kind)>> {
    let dib = formats.contains(&8) || formats.contains(&17);
    let mut out = vec![];
    for &f in formats {
        let kind = match f {
            // CF_TEXT and CF_OEMTEXT.
            1 | 7 => continue,
            // CF_BITMAP and CF_PALETTE come with a DIB; CF_METAFILEPICT with a metafile.
            2 | 9 if dib => continue,
            3 if formats.contains(&ENHMETAFILE) => continue,
            ENHMETAFILE => Kind::Metafile,
            // SYLK, DIF, TIFF, DIB, PENDATA, RIFF, WAVE, Unicode text, files, locale, DIBV5.
            4 | 5 | 6 | 8 | 10 | 11 | 12 | UNICODE_TEXT | 15 | 16 | 17 => Kind::Bytes,
            0xC000..=0xFFFF => Kind::Bytes,
            // Owner display, private and GDI object formats, and any other handle.
            _ => return None,
        };
        out.push((f, kind));
    }
    Some(out)
}

/// The clipboard, open until dropped.
struct Open;
impl Open {
    fn new() -> Option<Self> {
        for _ in 0..10 {
            // No owner window: the worker has no message loop to answer clipboard messages.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub(super) struct Saved(Vec<(u32, Kind, Vec<u8>)>);
fn bytes(handle: HANDLE) -> Option<Vec<u8>> {
    let g = HGLOBAL(handle.0);
    unsafe {
        let size = GlobalSize(g);
        if size == 0 || size > LIMIT {
            return None;
        }
        let p = GlobalLock(g);
        if p.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(p.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(g);
        Some(data)
    }
}
fn metafile(handle: HANDLE) -> Option<Vec<u8>> {
    let m = HENHMETAFILE(handle.0);
    let n = unsafe { GetEnhMetaFileBits(m, None) } as usize;
    if n == 0 || n > LIMIT {
        return None;
    }
    let mut data = vec![0u8; n];
    (unsafe { GetEnhMetaFileBits(m, Some(&mut data)) } as usize == n).then_some(data)
}
/// Everything on the clipboard, or `None` when it can't all be put back.
pub(super) fn save() -> Option<Saved> {
    let _open = Open::new()?;
    let mut formats = vec![];
    let mut f = 0;
    loop {
        f = unsafe { EnumClipboardFormats(f) };
        if f == 0 {
            break;
        }
        if formats.len() >= 256 {
            return None;
        }
        formats.push(f);
    }
    let mut total = 0;
    let mut saved = vec![];
    for (f, kind) in plan(&formats)? {
        let handle = unsafe { GetClipboardData(f) }.ok()?;
        let data = match kind {
            Kind::Bytes => bytes(handle)?,
            Kind::Metafile => metafile(handle)?,
        };
        total += data.len();
        if total > LIMIT {
            return None;
        }
        saved.push((f, kind, data));
    }
    Some(Saved(saved))
}
fn put_bytes(format: u32, data: &[u8]) -> bool {
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else {
            return false;
        };
        let p = GlobalLock(g);
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast::<u8>(), data.len());
        let _ = GlobalUnlock(g);
        // On success the clipboard owns the memory.
        if SetClipboardData(format, Some(HANDLE(g.0))).is_err() {
            let _ = GlobalFree(Some(g));
            return false;
        }
        true
    }
}
fn put_metafile(data: &[u8]) -> bool {
    let m = unsafe { SetEnhMetaFileBits(data) };
    if m.is_invalid() {
        return false;
    }
    if unsafe { SetClipboardData(ENHMETAFILE, Some(HANDLE(m.0))) }.is_err() {
        let _ = unsafe { DeleteEnhMetaFile(Some(m)) };
        return false;
    }
    true
}
/// Asks clipboard history, cloud clipboard and clipboard managers to skip what is on the
/// clipboard now.
fn keep_private() {
    let zero = 0u32.to_ne_bytes();
    for name in [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ] {
        let format = unsafe { RegisterClipboardFormatW(name) };
        if format != 0 {
            put_bytes(format, &zero);
        }
    }
}
/// Puts `text` on the clipboard, kept out of history. Returns the clipboard's sequence number
/// afterwards, to tell whether anything replaced it since.
pub(super) fn put(text: &str) -> Option<u32> {
    let wide: Vec<u8> = text
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_ne_bytes)
        .collect();
    {
        let _open = Open::new()?;
        unsafe { EmptyClipboard() }.ok()?;
        if !put_bytes(UNICODE_TEXT, &wide) {
            return None;
        }
        keep_private();
    }
    Some(sequence())
}
pub(super) fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
/// Puts back what `save` kept.
pub(super) fn restore(saved: &Saved) -> bool {
    let Some(_open) = Open::new() else {
        return false;
    };
    if unsafe { EmptyClipboard() }.is_err() {
        return false;
    }
    let mut all = true;
    for (f, kind, data) in &saved.0 {
        all &= match kind {
            Kind::Bytes => put_bytes(*f, data),
            Kind::Metafile => put_metafile(data),
        };
    }
    if !saved.0.is_empty() {
        keep_private()
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_windows_makes_are_left_to_it() {
        // Text copied from a Unicode app: ANSI and OEM text are made from it.
        assert_eq!(
            plan(&[13, 16, 1, 7]),
            Some(vec![(13, Kind::Bytes), (16, Kind::Bytes)])
        );
        // An image: the bitmap and palette come from the DIB.
        assert_eq!(
            plan(&[8, 2, 17, 9]),
            Some(vec![(8, Kind::Bytes), (17, Kind::Bytes)])
        );
        // An Office copy: registered formats and a metafile.
        assert_eq!(
            plan(&[0xC1A0, 14, 3]),
            Some(vec![(0xC1A0, Kind::Bytes), (14, Kind::Metafile)])
        );
        assert_eq!(plan(&[]), Some(vec![]));
    }
    #[test]
    fn formats_that_cannot_come_back_refuse_the_paste() {
        // Owner display, private and GDI object formats.
        assert_eq!(plan(&[13, 0x80]), None);
        assert_eq!(plan(&[13, 0x200]), None);
        assert_eq!(plan(&[0x300]), None);
        // A metafile picture or bitmap with nothing to make it from.
        assert_eq!(plan(&[3]), None);
        assert_eq!(plan(&[2]), None);
    }
}
