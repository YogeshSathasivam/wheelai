//! The installed apps and their icons, for picking where WheelAI stays out.
use super::bundle_id;
use std::ptr;

/// Every app in the Applications folders, as (name, bundle ID), sorted by name, for picking apps
/// to keep WheelAI out of: `/Applications`, `/System/Applications` and `~/Applications`, and one
/// folder down in each (Utilities, or a maker's folder). Names are as Finder shows them, from the
/// bundle's folder name. Only each bundle's Info.plist is read; apps without a bundle ID, and
/// WheelAI itself, are left out.
pub fn installed_apps() -> Vec<crate::App> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let roots = [
        Some("/Applications".into()),
        Some("/System/Applications".into()),
        home.map(|h| h.join("Applications")),
    ];
    let mut apps = Vec::new();
    for root in roots.into_iter().flatten() {
        collect_apps(&root, 1, &mut apps)
    }
    listing(apps)
}
/// The apps to show: each bundle ID once, however many copies there are and whatever they're
/// called, keeping the first folder's; sorted by name.
fn listing(mut apps: Vec<crate::App>) -> Vec<crate::App> {
    let mut seen = std::collections::HashSet::from(["app.wheelai.wheelai".to_string()]);
    apps.retain(|a| !a.id.is_empty() && seen.insert(a.id.to_lowercase()));
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    apps
}
/// The `.app` bundles in `dir`, looking `depth` more folders down but never inside a bundle.
fn collect_apps(dir: &std::path::Path, depth: u8, out: &mut Vec<crate::App>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file) = path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        if let Some(name) = file.strip_suffix(".app") {
            if let Some(p) = path.to_str() {
                out.push(crate::App {
                    name: name.to_string(),
                    id: bundle_id(p),
                    path: p.to_string(),
                })
            }
        } else if depth > 0 && !file.starts_with('.') && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            collect_apps(&path, depth - 1, out)
        }
    }
}

/// The app's icon as Finder shows it (`NSWorkspace.iconForFile`), drawn `px` pixels square into
/// a bitmap, as straight-alpha RGBA rows from the top. `None` when AppKit can't make the bitmap.
pub fn app_icon(path: &str, px: u32) -> Option<Vec<u8>> {
    // Called off the main thread, which has no autorelease pool of its own.
    objc2::rc::autoreleasepool(|_| draw_icon(path, px))
}
fn draw_icon(path: &str, px: u32) -> Option<Vec<u8>> {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext,
        NSImageInterpolation, NSWorkspace,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    let n = px as isize;
    // 8-bit RGBA, premultiplied, rows packed: the layout a bitmap graphics context draws into.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            n,
            n,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            n * 4,
            32,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    context.setImageInterpolation(NSImageInterpolation::High);
    let size = px as f64;
    image.drawInRect_fromRect_operation_fraction(
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(size, size)),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(0., 0.)),
        NSCompositingOperation::SourceOver,
        1.,
    );
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let data = bitmap.bitmapData();
    let row = bitmap.bytesPerRow() as usize;
    if data.is_null() || row < px as usize * 4 {
        return None;
    }
    let mut rgba = Vec::with_capacity(px as usize * px as usize * 4);
    for y in 0..px as usize {
        let line = unsafe { std::slice::from_raw_parts(data.add(y * row), px as usize * 4) };
        for p in line.as_chunks::<4>().0 {
            // Undo the premultiplied alpha the context draws with.
            let a = p[3] as u32;
            let straight = |c: u8| {
                (c as u32 * 255 + a / 2)
                    .checked_div(a)
                    .map_or(0, |v| v.min(255) as u8)
            };
            rgba.extend([straight(p[0]), straight(p[1]), straight(p[2]), p[3]]);
        }
    }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_copies_of_an_app_are_listed_once() {
        let app = |name: &str, id: &str| crate::App {
            name: name.into(),
            id: id.into(),
            path: format!("/{name}.app"),
        };
        let shown = listing(vec![
            app("Notes", "com.example.notes"),
            app("Mail", "com.example.mail"),
            app("Notes copy", "com.example.Notes"),
            app("Alpha", "com.example.notes"),
            app("No ID", ""),
            app("WheelAI", "app.WheelAI.WheelAI"),
        ]);
        let names: Vec<_> = shown.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Mail", "Notes"]);
    }
    #[test]
    fn installed_apps_come_from_the_applications_folders() {
        let started = std::time::Instant::now();
        let apps = installed_apps();
        println!("{} apps in {:?}", apps.len(), started.elapsed());
        // Every Mac has Calculator, in /System/Applications.
        let calculator = apps
            .iter()
            .find(|a| a.name == "Calculator")
            .expect("Calculator");
        assert_eq!(calculator.id, "com.apple.calculator");
        // Its icon is drawn, mostly opaque in the middle.
        let icon = app_icon(&calculator.path, 64).expect("icon");
        assert_eq!(icon.len(), 64 * 64 * 4);
        assert!(icon[(32 * 64 + 32) * 4 + 3] > 200);
        let started = std::time::Instant::now();
        let drawn = apps
            .iter()
            .filter(|a| app_icon(&a.path, 64).is_some())
            .count();
        println!("{drawn} icons in {:?}", started.elapsed());
        // Sorted by name, one entry per bundle ID, and never WheelAI.
        assert!(
            apps.windows(2)
                .all(|w| w[0].name.to_lowercase() <= w[1].name.to_lowercase())
        );
        let ids: std::collections::HashSet<_> = apps.iter().map(|a| &a.id).collect();
        assert_eq!(ids.len(), apps.len());
        assert!(!apps.iter().any(|a| a.id == "app.WheelAI.WheelAI"));
    }
}
