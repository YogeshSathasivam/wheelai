//! WheelAI's overlay windows. The wheel's opens at the pointer, for picking. The bubble's sits in
//! the middle of the bottom or top of the screen the mouse is on, sliding in from that edge, and
//! says how things went. Both draw the same `Panel`; they're apart, so the wheel closes where it is
//! while the bubble opens in its own place. Two more mark the places the bubble can go while it's dragged (`bubble/carry.rs`).
use super::*;
use crate::panel::Mode;
use crate::workflow::Stage;
use rune::{El, Spring, SpringPair, Transition, el};
use wheelai_platform::{Screen, Taken};

mod carry;
pub use carry::hold;

pub type Overlay = OverlayHandle<Panel>;
/// How far the bubble sits from the Dock, the menu bar, the taskbar or the edge of the screen.
const GAP: f32 = 24.;
/// Clear space round the bubble in its window, so its shadow isn't cut off.
const ROOM: f32 = 56.;
/// The bubble's window: the longest message with a button, and the room round it.
const SIZE: (f32, f32) = (576., crate::status::PILL + 2. * ROOM);
/// How long any of the windows takes to fade away.
const FADE: Duration = Duration::from_millis(140);
/// How long the bubble takes to slide away, long enough for its motion to finish.
const SLIDE: Duration = Duration::from_millis(220);
/// How far the bubble slides as it comes and goes: nearly all the room its window has, so it
/// comes from the edge it sits at.
const TRAVEL: f32 = ROOM - 8.;
/// The bubble slides in without overshoot, and leaves a little faster.
const SLIDES: SpringPair = SpringPair::new(Spring::new(0.42, 0.), Spring::new(0.24, 0.));

/// Whether the bubble shows at the bottom of the screen or the top.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Side {
    #[default]
    Bottom,
    Top,
}
impl Side {
    /// In the order of `wheelai_core::SIDES`, which names them.
    const ALL: [Side; 2] = [Side::Bottom, Side::Top];
    pub fn named(name: &str) -> Side {
        let at = wheelai_core::SIDES.iter().position(|s| *s == name);
        Side::ALL[at.unwrap_or(0)]
    }
    fn name(self) -> &'static str {
        wheelai_core::SIDES[self as usize]
    }
    fn taken(self, t: &Taken) -> f32 {
        match self {
            Side::Bottom => t.bottom,
            Side::Top => t.top,
        }
    }
}
/// The overlay windows, and what's kept while the bubble is dragged.
#[derive(Default)]
pub struct Overlays {
    wheel: Option<Overlay>,
    bubble: Option<Overlay>,
    carry: carry::Carry,
}

/// Whether the wheel's window shows `stage`, or the bubble's; neither when nothing shows.
fn on_wheel(stage: Stage) -> Option<bool> {
    match stage {
        Stage::Hidden => None,
        Stage::Floating | Stage::Picking => Some(true),
        _ => Some(false),
    }
}
/// Where a window with `room` round what it draws goes, to show it at the bubble's place on
/// `side`. Rune already measures from inside the taskbar on Windows, but
/// from the edge of the screen on macOS, so there the Dock and menu bar are added.
fn place(side: Side, taken: &Taken, room: f32) -> OverlayPlacement {
    let taken = if cfg!(windows) { 0. } else { side.taken(taken) };
    OverlayPlacement::Edge {
        edge: match side {
            Side::Bottom => rune::ScreenEdge::Bottom,
            Side::Top => rune::ScreenEdge::Top,
        },
        margin: taken + GAP - room,
        align: rune::Align::Center,
        inset: 0.,
    }
}
fn at_pointer(half: f32) -> OverlayPlacement {
    OverlayPlacement::AtPointer {
        offset: (-half, -half),
    }
}
fn options(placement: OverlayPlacement) -> OverlayOptions {
    OverlayOptions {
        display: DisplayTarget::UnderPointer,
        placement: Some(placement),
        // Debug builds may opt in to screen recording for visual testing.
        exclude_from_capture: !cfg!(debug_assertions)
            || std::env::var_os("WHEELAI_CAPTURE").is_none(),
        ..Default::default()
    }
}
/// Makes the windows. `wheelai_platform` knows the wheel's and the bubble's by these names.
pub fn overlays(app: &mut App<State>, h: &AppHandle<State>) -> Overlays {
    let pressed = |placement| OverlayOptions {
        input: OverlayInput::Regions,
        keys: KeyPolicy::OnDemand,
        prewarm: true,
        ..options(placement)
    };
    let wheel = app.overlay(
        OverlaySpec::new("WheelAI actions", (440., 440.), panel::view)
            .options(pressed(at_pointer(220.)))
            .animate_reveal()
            .on_key(panel::key),
        Panel::new(h.clone(), Mode::Floating),
    );
    let bubble = app.overlay(
        OverlaySpec::new("WheelAI status", SIZE, panel::view)
            .options(OverlayOptions {
                // Above the places it's dragged over.
                level: rune::OverlayLevel::AboveStatus,
                ..pressed(place(Side::Bottom, &Taken::default(), ROOM))
            })
            // Dragged, it follows the pointer right up to the screen's edges.
            .pointer_edge(rune::PointerEdgePolicy::AllowOverflow)
            .animate_reveal()
            .on_key(panel::key),
        Panel::new(h.clone(), Mode::Gone),
    );
    Overlays {
        wheel: Some(wheel),
        bubble: Some(bubble),
        carry: carry::Carry::new(app),
    }
}
/// The bubble round `content`, sliding in from the edge of the screen it sits at and back out to
/// it. What's in it arrives with it as one piece; later changes play their own motion.
pub fn slide(edge: Side, content: El) -> El {
    let from = match edge {
        Side::Bottom => TRAVEL,
        Side::Top => -TRAVEL,
    };
    el().key("bubble")
        .transition(
            Transition::offset(0., from)
                .combined(Transition::opacity())
                .springs(SLIDES),
        )
        .child(el().key("whole").mount_whole().child(content))
}
/// Slides the bubble out to its edge, then hides its window.
fn slide_out(o: &Overlay, edge: Side) {
    o.update(move |p, tx| {
        tx.animated();
        p.edge = edge;
        p.away = true
    });
    o.fade_out(SLIDE)
}
impl State {
    fn overlay_for(&self, stage: Stage) -> Option<&Overlay> {
        if on_wheel(stage)? {
            self.overlays.wheel.as_ref()
        } else {
            self.overlays.bubble.as_ref()
        }
    }
    /// The overlay window that's showing.
    pub fn shown(&self) -> Option<&Overlay> {
        self.overlay_for(self.stage)
    }
    /// Where on the screen the bubble shows.
    pub(crate) fn side(&self) -> Side {
        Side::named(&self.settings.bubble)
    }
    /// The bubble's place on the screen the mouse is on now.
    fn bubble_place(&self) -> OverlayPlacement {
        let screen = wheelai_platform::mouse_screen().unwrap_or_default();
        place(self.side(), &screen.taken, ROOM)
    }
    /// The window for the stage just reached from `before`, moved to its place, with the other
    /// one fading away. The wheel moves to the pointer only as it opens; the bubble looks for the
    /// mouse's screen each time, unless it's being dragged.
    pub(crate) fn hand_over(&mut self, before: Stage) -> Option<Overlay> {
        let now = on_wheel(self.stage)?;
        let was = on_wheel(before);
        if let Some(w) = was
            && w != now
            && let Some(o) = self.overlay_for(before).cloned()
        {
            self.leave(&o, w);
            self.let_go()
        }
        let o = self.shown()?.clone();
        if !now {
            if !self.carrying() {
                o.set_placement(Some(self.bubble_place()))
            }
        } else if was != Some(true) || self.stage == Stage::Floating {
            let half = if self.stage == Stage::Floating {
                196.
            } else {
                220.
            };
            o.set_placement(Some(at_pointer(half)))
        }
        Some(o)
    }
    pub(crate) fn fade_shown(&mut self) {
        if let Some(wheel) = on_wheel(self.stage)
            && let Some(o) = self.shown()
        {
            wheelai_platform::return_keys();
            self.leave(o, wheel)
        }
        self.let_go();
    }
    /// Sends `o`, the wheel's window or the bubble's, away, and forgets what it showed once it's
    /// gone, so the next thing it shows arrives afresh.
    fn leave(&self, o: &Overlay, wheel: bool) {
        o.release_keys();
        if wheel {
            o.fade_out(FADE)
        } else {
            slide_out(o, self.side())
        }
        o.after_hidden(move |p, _| {
            p.app.update(move |s, _| {
                // It may be on its way back already, somewhere else.
                if on_wheel(s.stage) == Some(wheel) {
                    return;
                }
                let o = if wheel {
                    &s.overlays.wheel
                } else {
                    &s.overlays.bubble
                };
                if let Some(o) = o {
                    o.update(|p, _| p.mode = Mode::Gone)
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_picking_happens_at_the_pointer() {
        assert_eq!(on_wheel(Stage::Hidden), None);
        for s in [Stage::Floating, Stage::Picking] {
            assert_eq!(on_wheel(s), Some(true), "{s:?}")
        }
        for s in [
            Stage::Busy,
            Stage::Done,
            Stage::Result,
            Stage::Note,
            Stage::Fix,
            Stage::Updating,
        ] {
            assert_eq!(on_wheel(s), Some(false), "{s:?}")
        }
    }
    /// The bubble alone, saying something, as its window draws it.
    struct One {
        edge: Side,
        away: bool,
        says: &'static str,
    }
    fn one(o: &One, _: &mut rune::Cx<One>) -> El {
        let content = if o.away {
            el()
        } else {
            slide(
                o.edge,
                el().key("says").size(200., 54.).child(rune::text(o.says)),
            )
        };
        rune::col().w_full().h_full().center().child(content)
    }
    #[test]
    fn the_bubble_slides_in_from_its_edge_and_back() {
        for (edge, sign) in [(Side::Bottom, 1.), (Side::Top, -1.)] {
            let start = One {
                edge,
                away: true,
                says: "one",
            };
            let mut r = rune::Runtime::new(start, one, SIZE, rune::Env::new(true, 1.));
            let step = 1. / 120.;
            // How far it is from its place, towards its edge.
            let off = |r: &rune::Runtime<One>| {
                r.elements()
                    .iter()
                    .find(|e| e.path.ends_with("says"))
                    .map(|e| (e.rect[1] - ROOM) * sign)
            };
            r.frame(step);
            r.update(|o, tx| {
                tx.animated();
                o.away = false
            });
            r.frame(step);
            let mut last = off(&r).unwrap();
            assert!(last > TRAVEL * 0.8, "{edge:?} starts at {last}");
            for _ in 0..120 {
                r.frame(step);
                let now = off(&r).unwrap();
                // Always closer, never past its place, and never in a jump.
                assert!(now <= last + 0.01 && now > -0.5, "{edge:?} {last} to {now}");
                assert!(last - now < 6., "{edge:?} jumped {last} to {now}");
                last = now
            }
            assert!(last.abs() < 0.1, "{edge:?} rests at {last}");
            // New words change in place.
            r.update(|o, tx| {
                tx.animated();
                o.says = "two"
            });
            r.frame(step);
            assert!(off(&r).unwrap().abs() < 0.1);
            r.update(|o, tx| {
                tx.animated();
                o.away = true
            });
            for _ in 0..(SLIDE.as_secs_f64() * 60.) as usize {
                r.frame(step);
            }
            assert!(off(&r).is_none_or(|n| n > TRAVEL * 0.5), "{edge:?} stayed");
        }
    }
    #[test]
    fn every_side_has_its_name() {
        for (side, name) in Side::ALL.into_iter().zip(wheelai_core::SIDES) {
            assert_eq!(side.name(), name);
            assert_eq!(format!("{side:?}"), name);
            assert_eq!(Side::named(name), side)
        }
    }
    #[test]
    fn the_bubble_clears_the_dock_and_menu_bar() {
        let taken = Taken {
            top: 33.,
            bottom: 81.,
        };
        for (side, bar) in Side::ALL.into_iter().zip([81., 33.]) {
            let OverlayPlacement::Edge { margin, .. } = place(side, &taken, ROOM) else {
                panic!("not on an edge")
            };
            // The bubble is `ROOM` in from its window's edge.
            let bar = if cfg!(windows) { 0. } else { bar };
            assert_eq!(margin + ROOM, bar + GAP, "{side:?}");
        }
    }
}
