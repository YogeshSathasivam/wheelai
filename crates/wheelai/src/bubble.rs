//! WheelAI's two overlay windows, which draw the same `Panel`. The wheel's opens at the pointer,
//! for picking. The bubble's sits at the bottom centre of the screen the mouse is on and says how
//! things went. Apart, so the wheel closes where it is while the bubble opens in its own place.
use super::*;
use crate::panel::Mode;
use crate::workflow::Stage;

pub type Overlay = OverlayHandle<Panel>;
/// How far the bubble sits above the Dock, the taskbar or the bottom of the screen.
const GAP: f32 = 24.;
/// Clear space round the bubble in its window, so its shadow isn't cut off.
const ROOM: f32 = 56.;
/// The bubble's window: the longest message with a button, and the room round it.
const SIZE: (f32, f32) = (576., crate::status::PILL + 2. * ROOM);
/// How long either window takes to fade away.
const FADE: Duration = Duration::from_millis(140);

/// Whether the wheel's window shows `stage`, or the bubble's; neither when nothing shows.
fn on_wheel(stage: Stage) -> Option<bool> {
    match stage {
        Stage::Hidden => None,
        Stage::Floating | Stage::Picking => Some(true),
        _ => Some(false),
    }
}
/// The bubble's place, with `dock` points at the bottom of the screen taken.
fn place(dock: f32) -> OverlayPlacement {
    OverlayPlacement::Edge {
        edge: rune::ScreenEdge::Bottom,
        margin: dock + GAP - ROOM,
        align: rune::Align::Center,
        inset: 0.,
    }
}
fn at_pointer(half: f32) -> OverlayPlacement {
    OverlayPlacement::AtPointer {
        offset: (-half, -half),
    }
}
/// Makes the wheel's window and the bubble's. `wheelai_platform` knows them by these names.
pub fn overlays(app: &mut App<State>, h: &AppHandle<State>) -> (Overlay, Overlay) {
    let options = |placement| OverlayOptions {
        display: DisplayTarget::UnderPointer,
        placement: Some(placement),
        input: OverlayInput::Regions,
        keys: KeyPolicy::OnDemand,
        // Debug builds may opt in to screen recording for visual testing.
        exclude_from_capture: !cfg!(debug_assertions)
            || std::env::var_os("WHEELAI_CAPTURE").is_none(),
        prewarm: true,
        ..Default::default()
    };
    let wheel = app.overlay(
        OverlaySpec::new("WheelAI actions", (440., 440.), panel::view)
            .options(options(at_pointer(220.)))
            .animate_reveal()
            .on_key(panel::key),
        Panel::new(h.clone(), Mode::Floating),
    );
    let bubble = app.overlay(
        OverlaySpec::new("WheelAI status", SIZE, panel::view)
            .options(options(place(0.)))
            .animate_reveal()
            .on_key(panel::key),
        Panel::new(h.clone(), Mode::Gone),
    );
    (wheel, bubble)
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
            self.overlay.as_ref()
        } else {
            self.bubble.as_ref()
        }
    }
    /// The overlay window that's showing.
    pub fn shown(&self) -> Option<&Overlay> {
        self.overlay_for(self.stage)
    }
    /// The window for the stage just reached from `before`, moved to its place, with the other
    /// one fading away. The wheel moves to the pointer only as it opens; the bubble looks for the
    /// mouse's screen each time.
    pub(crate) fn hand_over(&self, before: Stage) -> Option<&Overlay> {
        let now = on_wheel(self.stage)?;
        let was = on_wheel(before);
        if was.is_some_and(|w| w != now)
            && let Some(o) = self.overlay_for(before)
        {
            fade(o, true)
        }
        let o = self.shown()?;
        if !now {
            o.set_placement(Some(place(wheelai_platform::bottom_inset())))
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
    pub(crate) fn fade_shown(&self) {
        if let Some(o) = self.shown() {
            wheelai_platform::return_keys();
            fade(o, on_wheel(self.stage) == Some(false))
        }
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
    fn the_bubble_clears_the_dock() {
        for dock in [0., 4., 81.] {
            let OverlayPlacement::Edge { edge, margin, .. } = place(dock) else {
                panic!("not on an edge")
            };
            assert_eq!(edge, rune::ScreenEdge::Bottom);
            // The bubble is in the middle of its window, `ROOM` from the bottom.
            assert_eq!(margin + (SIZE.1 - crate::status::PILL) / 2., dock + GAP);
        }
    }
}
