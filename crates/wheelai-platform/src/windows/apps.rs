//! The apps to choose from in Settings ▸ Never use in: everything in the Start menu's All apps
//! list (the shell's Applications folder), with the icons Windows shows for them.
use std::collections::HashSet;
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS,
            DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        UI::Shell::{
            BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
            IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
            SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
            SIIGBF_ICONONLY,
        },
    },
    core::{GUID, HSTRING, Interface, PWSTR},
};

/// COM on this thread for as long as it lives, left as it was found.
struct Com(bool);
impl Com {
    fn new() -> Self {
        // A thread already in the multithreaded apartment keeps it (RPC_E_CHANGED_MODE).
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
fn take(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}
fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    take(unsafe { item.GetDisplayName(kind) }.ok()?)
}
/// `System.Link.TargetParsingPath`: the file a Start menu shortcut opens.
const TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};
fn target(item: &IShellItem) -> Option<String> {
    let item = item.cast::<IShellItem2>().ok()?;
    take(unsafe { item.GetString(&TARGET) }.ok()?)
}
fn exe_of(path: &str) -> Option<String> {
    let file = path.rsplit(['\\', '/']).next()?.trim().to_lowercase();
    (file.len() > 4 && file.ends_with(".exe")).then_some(file)
}
/// The ID an app is kept out by: a Store app's package family, or a desktop app's executable
/// file name, as the checks in `target.rs` see them. `None` for anything that isn't an app.
fn app_id(parsing: &str, target: Option<&str>) -> Option<String> {
    if let Some((family, _)) = parsing.split_once('!')
        && !parsing.contains('\\')
        && !family.is_empty()
    {
        return Some(family.to_string());
    }
    target.and_then(exe_of).or_else(|| exe_of(parsing))
}
/// Web apps installed from Chrome or Edge open through these, but run as the browser itself, so
/// only the browser's own entry can keep WheelAI out of them.
const WEB_APPS: [&str; 2] = ["chrome_proxy.exe", "msedge_proxy.exe"];
fn keep(name: &str, id: &str) -> bool {
    !name.to_lowercase().contains("uninstall")
        && !id.eq_ignore_ascii_case("wheelai.exe")
        && !WEB_APPS.iter().any(|w| id.eq_ignore_ascii_case(w))
}

/// Every app in the Start menu's All apps list, sorted by name. Each is listed once, under the
/// ID exclusions keep; uninstallers, documents, links and WheelAI itself are left out.
pub fn installed_apps() -> Vec<crate::App> {
    let _com = Com::new();
    let Ok(folder) = (unsafe {
        SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
    }) else {
        return vec![];
    };
    let Ok(items) = (unsafe { folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) })
    else {
        return vec![];
    };
    let mut apps = vec![];
    loop {
        let mut batch: [Option<IShellItem>; 32] = Default::default();
        let mut got = 0u32;
        if unsafe { items.Next(&mut batch, Some(&mut got)) }.is_err() || got == 0 {
            break;
        }
        for item in batch.iter().take(got as usize).flatten() {
            let (Some(display), Some(parsing)) = (
                name(item, SIGDN_NORMALDISPLAY),
                name(item, SIGDN_PARENTRELATIVEPARSING),
            ) else {
                continue;
            };
            let Some(id) = app_id(&parsing, target(item).as_deref()) else {
                continue;
            };
            if keep(&display, &id) {
                apps.push(crate::App {
                    name: display,
                    id,
                    path: parsing,
                })
            }
        }
        if apps.len() > 4000 {
            break;
        }
    }
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    let mut seen = HashSet::new();
    apps.retain(|a| seen.insert(a.id.to_lowercase()));
    apps
}

/// Deletes a GDI object when dropped.
struct Gdi(HGDIOBJ);
impl Drop for Gdi {
    fn drop(&mut self) {
        let _ = unsafe { DeleteObject(self.0) };
    }
}
/// The app's icon as the Start menu shows it, `px` pixels square, as straight-alpha RGBA rows
/// from the top. `None` when Windows has no icon that size.
pub fn app_icon(path: &str, px: u32) -> Option<Vec<u8>> {
    let _com = Com::new();
    let item = HSTRING::from(format!("shell:AppsFolder\\{path}"));
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&item, None) }.ok()?;
    let size = windows::Win32::Foundation::SIZE {
        cx: px as i32,
        cy: px as i32,
    };
    let bitmap: HBITMAP = unsafe { factory.GetImage(size, SIIGBF_ICONONLY) }.ok()?;
    let _owned = Gdi(bitmap.into());
    let mut info = BITMAP::default();
    let read = unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut info as *mut BITMAP).cast()),
        )
    };
    if read == 0 || info.bmWidth != px as i32 || info.bmHeight.unsigned_abs() != px {
        return None;
    }
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: px as i32,
            // Negative: rows from the top.
            biHeight: -(px as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; px as usize * px as usize * 4];
    let dc = unsafe { CreateCompatibleDC(None) };
    if dc.is_invalid() {
        return None;
    }
    let lines = unsafe {
        GetDIBits(
            dc,
            bitmap,
            0,
            px,
            Some(bgra.as_mut_ptr().cast()),
            &mut header,
            DIB_RGB_COLORS,
        )
    };
    let _ = unsafe { DeleteDC(dc) };
    (lines == px as i32).then(|| rgba(bgra))
}
/// Premultiplied BGRA to straight RGBA. An image with no alpha at all is opaque.
fn rgba(mut px: Vec<u8>) -> Vec<u8> {
    let opaque = px.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        } else if p[3] != 0 && p[3] != 255 {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_are_kept_by_package_family_or_executable() {
        assert_eq!(
            app_id("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", None).as_deref(),
            Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe")
        );
        assert_eq!(
            app_id(
                "MSEdge",
                Some(r"C:\Program Files (x86)\Microsoft\Edge\msedge.exe")
            )
            .as_deref(),
            Some("msedge.exe")
        );
        assert_eq!(
            app_id(
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\Notepad++\Notepad++.exe",
                None
            )
            .as_deref(),
            Some("notepad++.exe")
        );
        assert_eq!(app_id("https://example.com/help", None), None);
        assert_eq!(
            app_id(r"C:\Docs\readme.txt", Some(r"C:\Docs\readme.txt")),
            None
        );
        assert!(!keep("Uninstall Foo", "foo.exe"));
        assert!(!keep("WheelAI", "WheelAI.exe"));
        assert!(!keep("YouTube", "chrome_proxy.exe"));
        assert!(keep("Google Chrome", "chrome.exe"));
    }
    #[test]
    fn icons_become_straight_rgba() {
        assert_eq!(rgba(vec![10, 20, 30, 0]), vec![30, 20, 10, 255]);
        assert_eq!(
            rgba(vec![0, 0, 128, 128, 1, 2, 3, 0]),
            vec![255, 0, 0, 128, 3, 2, 1, 0]
        );
    }
    #[test]
    fn the_installed_apps_are_listed() {
        let apps = installed_apps();
        assert!(apps.iter().all(|a| !a.id.is_empty() && !a.name.is_empty()));
        let first = apps.first().map(|a| a.path.clone());
        if let Some(path) = first {
            // An icon, when there is one, is exactly the size asked for.
            if let Some(icon) = app_icon(&path, 32) {
                assert_eq!(icon.len(), 32 * 32 * 4);
            }
        }
    }
}
