//! The screen the mouse is on.
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};

/// How far the Dock reaches up from the bottom of the screen the mouse is on, in points: nothing
/// when it's at a side, hidden or on another screen. Main thread only; elsewhere it's nothing.
pub fn bottom_inset() -> f32 {
    let Some(mtm) = MainThreadMarker::new() else {
        return 0.;
    };
    let at = NSEvent::mouseLocation();
    // Counted from the bottom, a screen holds its top row of points and not the one below it.
    let holds = |s: &NSScreen| {
        let (o, size) = (s.frame().origin, s.frame().size);
        at.x >= o.x && at.x < o.x + size.width && at.y > o.y && at.y <= o.y + size.height
    };
    let Some(screen) = NSScreen::screens(mtm).iter().find(|s| holds(s)) else {
        return 0.;
    };
    (screen.visibleFrame().origin.y - screen.frame().origin.y).max(0.) as f32
}
