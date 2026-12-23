//! The screen the mouse is on.
use crate::{Screen, Taken};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};

/// The screen the mouse is on, with what the menu bar and the Dock take of it. Main thread only;
/// elsewhere there's none.
pub fn mouse_screen() -> Option<Screen> {
    let mtm = MainThreadMarker::new()?;
    let at = NSEvent::mouseLocation();
    // Counted from the bottom, a screen holds its top row of points and not the one below it.
    let holds = |s: &NSScreen| {
        let (o, size) = (s.frame().origin, s.frame().size);
        at.x >= o.x && at.x < o.x + size.width && at.y > o.y && at.y <= o.y + size.height
    };
    let screen = NSScreen::screens(mtm).iter().find(|s| holds(s))?;
    let (all, free) = (screen.frame(), screen.visibleFrame());
    let (right, top) = (
        all.origin.x + all.size.width,
        all.origin.y + all.size.height,
    );
    let reach = |v: f64| v.max(0.) as f32;
    Some(Screen {
        mouse: ((at.x - all.origin.x) as f32, (top - at.y) as f32),
        size: (all.size.width as f32, all.size.height as f32),
        origin: (all.origin.x as i32, all.origin.y as i32),
        taken: Taken {
            top: reach(top - free.origin.y - free.size.height),
            bottom: reach(free.origin.y - all.origin.y),
            left: reach(free.origin.x - all.origin.x),
            right: reach(right - free.origin.x - free.size.width),
        },
    })
}
