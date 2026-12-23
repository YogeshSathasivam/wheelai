//! WheelAI's overlay windows. The wheel's opens at the pointer, for picking. The bubble's sits in
//! the middle of one side of the screen the mouse is on and says how things went. Both draw the
//! same `Panel`; they're apart, so the wheel closes where it is while the bubble opens in its own
//! place. Four more mark the places the bubble can go while it's dragged (`bubble/carry.rs`).
use super::*;
use crate::panel::Mode;
use crate::workflow::Stage;
use wheelai_platform::{Screen, Taken};

mod carry;
pub use carry::hold;

pub type Overlay = OverlayHandle<Panel>;
/// How far the bubble sits from the Dock, the menu bar, the taskbar or the edge of the screen.
const GAP: f32 = 24.;
/// Clear space round the bubble in its window, so its shadow isn't cut off.
pub const ROOM: f32 = 56.;
/// The bubble's window: the longest message with a button, and the room round it.
const SIZE: (f32, f32) = (576., crate::status::PILL + 2. * ROOM);
/// How long any of the windows takes to fade away.
const FADE: Duration = Duration::from_millis(140);

/// The side of the screen the bubble shows at.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Side {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}
impl Side {
    /// In the order of `wheelai_core::SIDES`, which names them.
    const ALL: [Side; 4] = [Side::Bottom, Side::Top, Side::Left, Side::Right];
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
            Side::Left => t.left,
            Side::Right => t.right,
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
            Side::Left => rune::ScreenEdge::Left,
            Side::Right => rune::ScreenEdge::Right,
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
/// Fades the window for `stage` away. A bubble leaves nothing behind, so the next one arrives
/// afresh, and nor does the wheel once it has handed over to one.
fn fade(o: &Overlay, clear: bool) {
    o.release_keys();
    o.fade_out(FADE);
    if clear {
        o.after_hidden(|p, _| p.mode = Mode::Gone)
    }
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
    /// The side of the screen the bubble shows at.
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
        if was.is_some_and(|w| w != now)
            && let Some(o) = self.overlay_for(before).cloned()
        {
            fade(&o, true);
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
        if let Some(o) = self.shown() {
            wheelai_platform::return_keys();
            fade(o, on_wheel(self.stage) == Some(false))
        }
        self.let_go();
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
            left: 4.,
            right: 0.,
        };
        for (side, bar) in Side::ALL.into_iter().zip([81., 33., 4., 0.]) {
            let OverlayPlacement::Edge { margin, .. } = place(side, &taken, ROOM) else {
                panic!("not on an edge")
            };
            // The bubble is `ROOM` in from its window's edge.
            let bar = if cfg!(windows) { 0. } else { bar };
            assert_eq!(margin + ROOM, bar + GAP, "{side:?}");
        }
    }
}
