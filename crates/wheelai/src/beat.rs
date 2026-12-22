//! What Orbit does while nothing happens: a blink every few seconds, and the mark beside it (the
//! z's, a drop, a question mark) that stirs every other time.
//!
//! These are short animations started by a beat, never endless loops. A window that keeps drawing
//! holds about a hundred megabytes of graphics memory and keeps the processor busy; one that has
//! drawn nothing for two seconds gives it back. So between beats Orbit holds perfectly still.
use crate::mascot::{Personality, personality};
use crate::workflow::Stage;
use crate::*;
use rune::{Beat, Easing, El, LoopSpec, Sequence, Transition};
use std::sync::Mutex;

/// How long from one blink to the next.
const EVERY: Duration = Duration::from_millis(4600);
/// How long a blink takes: the last of its beats, with room for the frame that starts it.
const BLINK: Duration = Duration::from_millis(300);

/// How many beats there have been, and when the last one was. Every Orbit follows the same beat,
/// so it's kept here rather than passed to each one.
static LAST: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

fn last() -> (u32, Option<Instant>) {
    LAST.lock().map(|l| *l).unwrap_or_default()
}
fn start() {
    if let Ok(mut l) = LAST.lock() {
        *l = (l.0.wrapping_add(1), Some(Instant::now()))
    }
}
fn once(e: El, key: String, beats: &'static [Beat]) -> El {
    e.key(key)
        .transition(Transition::none())
        .looping(LoopSpec::sequence(Sequence::new(beats)))
}
/// `eyes` holding `open`, or blinking through `shut` if a beat has just begun. An Orbit that
/// appears between beats opens its eyes and waits for the next one.
pub fn blink(eyes: El, open: El, shut: impl FnOnce() -> El) -> El {
    match last() {
        (n, Some(at)) if at.elapsed() < BLINK => eyes
            .child(once(open, format!("open-{n}"), OPEN))
            .child(once(shut(), format!("shut-{n}"), SHUT)),
        _ => eyes.child(open.key("open").transition(Transition::none())),
    }
}
/// A mark that moves when it appears and at every other beat, then rests as it's drawn.
pub fn stir(mark: El, beats: &'static [Beat]) -> El {
    once(mark, format!("mark-{}", last().0 / 2), beats)
}
impl State {
    /// Starts the next beat when it's time, in the window while it's in use and in the overlay
    /// while it shows. A window behind another app rests, so it doesn't draw for nobody.
    /// Whether the window has something new to draw.
    pub fn beat(&mut self) -> bool {
        if personality() == Personality::Minimal || self.beaten.elapsed() < EVERY {
            return false;
        }
        let showing = self.stage != Stage::Hidden;
        if !self.active && !showing {
            return false;
        }
        self.beaten = Instant::now();
        start();
        if showing && let Some(o) = &self.overlay {
            o.update(|_, _| {})
        }
        self.active
    }
}

const OPEN: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.06).opacity(0.).easing(Easing::LINEAR),
    Beat::new(0.18).opacity(0.),
    Beat::new(0.24).easing(Easing::LINEAR),
];
const SHUT: &[Beat] = &[
    Beat::new(0.).opacity(0.),
    Beat::new(0.06).easing(Easing::LINEAR),
    Beat::new(0.18),
    Beat::new(0.24).opacity(0.).easing(Easing::LINEAR),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mascot::{Mood, orbit};
    use rune::{Cx, Env, Runtime};

    /// Draws `seconds` of Orbit and says whether it's still moving.
    fn moving(r: &mut Runtime<Mood>, seconds: f32) -> bool {
        for _ in 0..(seconds * 60.) as usize {
            r.frame(1. / 60.);
        }
        r.animating()
    }
    #[test]
    fn orbit_blinks_and_then_rests() {
        let view = |m: &Mood, _: &mut Cx<Mood>| orbit(88., *m).square().el();
        for mood in [Mood::Idle, Mood::Sleepy, Mood::Oops, Mood::Puzzled] {
            let mut r = Runtime::new(mood, view, (200., 200.), Env::new(true, 1.));
            r.frame(0.);
            assert!(!moving(&mut r, 4.), "{mood:?} never rests");
            // The second of two beats stirs the marks as well.
            start();
            start();
            r.update(|_, _| {});
            assert!(moving(&mut r, 0.1), "{mood:?} skipped its beat");
            assert!(!moving(&mut r, 4.), "{mood:?} never rests after a beat");
        }
        // Work in progress keeps moving.
        let mut r = Runtime::new(Mood::Thinking, view, (200., 200.), Env::new(true, 1.));
        r.frame(0.);
        assert!(moving(&mut r, 4.));
    }
}
