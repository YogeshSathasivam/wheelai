//! How long another app may take to answer. The floating button asks several times a second on
//! WheelAI's main thread, so an app that hangs would hang WheelAI too. No answer in time is
//! [`BUSY`], never a "no": what it would have said, such as that this is a password field, isn't
//! known.
use super::element;
use accessibility_sys::{
    AXError, AXUIElementCreateSystemWide, AXUIElementSetMessagingTimeout, kAXErrorCannotComplete,
};
use core_foundation::base::{CFRelease, CFType};
use std::{
    sync::{Mutex, Once},
    time::{Duration, Instant},
};

pub(crate) const BUSY: &str = "This app isn't answering";
/// The limit for every question, in seconds: what macOS 26 uses by itself (timed December 2026),
/// set here because Apple doesn't document it.
const ANSWER: f32 = 1.5;
/// The limit for the floating button, which can look again later.
const GLANCE: f32 = 0.5;
/// How long the floating button leaves an app alone that kept it waiting.
const REST: Duration = Duration::from_secs(3);

/// Sets [`ANSWER`] for the whole app, once.
pub(super) fn limit_all() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let all = AXUIElementCreateSystemWide();
        if !all.is_null() {
            AXUIElementSetMessagingTimeout(all, ANSWER);
            CFRelease(all.cast_const().cast())
        }
    })
}
/// Gives every question to `obj` the floating button's shorter limit.
pub(super) fn glance(obj: &CFType) {
    if let Ok(e) = element(obj) {
        unsafe { AXUIElementSetMessagingTimeout(e, GLANCE) };
    }
}
/// Whether a question asked at `asked` ran out of time. Apps also give this error at once, for
/// something they can't do.
pub(super) fn timed_out(error: AXError, asked: Instant) -> bool {
    error == kAXErrorCannotComplete && asked.elapsed().as_secs_f32() >= GLANCE * 0.8
}

/// The app the floating button leaves alone, and since when.
static RESTING: Mutex<Option<(i32, Instant)>> = Mutex::new(None);
pub(super) fn resting(pid: i32) -> bool {
    RESTING
        .lock()
        .is_ok_and(|r| r.is_some_and(|(p, since)| p == pid && since.elapsed() < REST))
}
pub(super) fn rest(pid: i32) {
    if let Ok(mut r) = RESTING.lock() {
        *r = Some((pid, Instant::now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macos::{attr, owned};
    use accessibility_sys::AXUIElementCreateApplication;
    #[test]
    fn only_a_wait_counts_as_no_answer() {
        let long_ago = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
        assert!(timed_out(kAXErrorCannotComplete, long_ago));
        assert!(!timed_out(kAXErrorCannotComplete, Instant::now()));
        assert!(!timed_out(accessibility_sys::kAXErrorNoValue, long_ago));
    }
    #[test]
    fn an_app_that_hangs_is_left_alone_for_a_while() {
        assert!(!resting(-7));
        rest(-7);
        assert!(resting(-7) && !resting(-8));
    }
    /// `WHEELAI_FROZEN` is the process id of an app stopped with `kill -STOP`.
    #[test]
    #[ignore = "Needs Accessibility and a stopped app's process id"]
    fn a_stopped_app_holds_nothing_up() {
        let pid = std::env::var("WHEELAI_FROZEN").unwrap().parse().unwrap();
        let ask = |quick: bool| {
            let root = owned(unsafe { AXUIElementCreateApplication(pid).cast() }).unwrap();
            if quick {
                glance(&root)
            }
            let asked = Instant::now();
            let answer = attr(&root, "AXFocusedUIElement").err();
            println!("quick {quick}: {answer:?} after {:?}", asked.elapsed());
            assert_eq!(answer, Some(BUSY));
            asked.elapsed().as_secs_f32()
        };
        limit_all();
        assert!(ask(false) < ANSWER + 0.5);
        assert!(ask(true) < GLANCE + 0.5);
    }
}
