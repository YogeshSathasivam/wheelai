//! Dragging the bubble to another side of the screen. It follows the mouse, on to another screen
//! too, while the four places it can go show; let go, it settles in the nearest and stays there
//! from then on.
use super::*;
use crate::mascot::mint;
use crate::status::PILL;
use rune::{Cursor, Cx, El, Phase, col, el};

/// How far the mouse moves before a press on the bubble is a drag.
const SLACK: f32 = 4.;
/// How long the bubble is away between where it's dropped and its place.
const HOP: Duration = Duration::from_millis(90);
/// How wide a place is drawn: about as wide as a bubble with a short message.
const WIDE: f32 = 220.;

/// The places' windows, in the order of [`Side::ALL`].
const WINDOWS: [&str; 4] = [
    "WheelAI place bottom",
    "WheelAI place top",
    "WheelAI place left",
    "WheelAI place right",
];
/// Clear space round a place in its window, for the nearest one to grow into.
const EASE: f32 = 8.;

/// What's kept while the bubble is dragged.
#[derive(Default)]
pub struct Carry {
    places: Vec<(Side, OverlayHandle<Place>)>,
    /// The nearest place, while it's dragged.
    near: Option<Side>,
    /// The screen it's over.
    over: Screen,
}
impl Carry {
    pub fn new(app: &mut App<State>) -> Self {
        let size = (WIDE + 2. * EASE, PILL + 2. * EASE);
        let mut window = |(side, name): (Side, &'static str)| {
            let at = place(side, &Taken::default(), EASE);
            let spec = OverlaySpec::new(name, size, view)
                .options(options(at))
                .release_gpu_when_hidden();
            (side, app.overlay(spec, Place::default()))
        };
        Self {
            places: Side::ALL
                .into_iter()
                .zip(WINDOWS)
                .map(&mut window)
                .collect(),
            ..Default::default()
        }
    }
}
/// The middle of the bubble's place on `side` of `s`.
fn spot(side: Side, s: &Screen) -> (f32, f32) {
    let (w, h) = s.size;
    let t = &s.taken;
    // Rune centres in the room the taskbar leaves on Windows, but on the whole screen on macOS.
    let (x, y) = if cfg!(windows) {
        ((t.left + w - t.right) / 2., (t.top + h - t.bottom) / 2.)
    } else {
        (w / 2., h / 2.)
    };
    let inward = side.taken(t) + GAP;
    match side {
        Side::Bottom => (x, h - inward - PILL / 2.),
        Side::Top => (x, inward + PILL / 2.),
        Side::Left => (inward + WIDE / 2., y),
        Side::Right => (w - inward - WIDE / 2., y),
    }
}
/// The side whose place is nearest the mouse.
fn nearest(s: &Screen) -> Side {
    let far = |side: &Side| {
        let (x, y) = spot(*side, s);
        (x - s.mouse.0).hypot(y - s.mouse.1)
    };
    let near = |a: &Side, b: &Side| far(a).total_cmp(&far(b));
    Side::ALL.into_iter().min_by(near).unwrap_or_default()
}

/// The bubble `content`, which can be dragged by anything on it but its button. The drag is held
/// here, round it, so it goes on when what the bubble says changes.
pub fn hold(content: El) -> El {
    el().key("hold")
        .cursor(Cursor::Grab)
        .on_drag(|p: &mut Panel, d, tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                if d.data == 0. {
                    if d.dx.hypot(d.dy) < SLACK {
                        return;
                    }
                    d.data = 1.;
                    let grab = d.window_point();
                    p.app.update(move |s, _| s.pick_up(grab))
                }
                p.app.update(|s, _| s.carry());
                // The bubble moves along, so the mouse can look still from inside its window.
                tx.drag_repeat_after(Duration::from_millis(30))
            }
            Phase::Up => {
                let keep = d.data != 0. && !d.cancelled();
                p.app.update(move |s, _| s.put_down(keep))
            }
        })
        .child(content)
}
impl State {
    pub(crate) fn carrying(&self) -> bool {
        self.overlays.carry.near.is_some()
    }
    /// Starts dragging the bubble, held at `grab` in its window.
    fn pick_up(&mut self, grab: [f32; 2]) {
        if on_wheel(self.stage) != Some(false) {
            return;
        }
        self.overlays.carry.near = Some(self.side());
        self.overlays.carry.over = Screen::default();
        if let Some(o) = &self.overlays.bubble {
            o.set_follow_pointer(true);
            o.set_placement(Some(OverlayPlacement::FollowPointer {
                offset: (-grab[0], -grab[1]),
            }))
        }
        self.carry();
        for (_, o) in &self.overlays.carry.places {
            o.show()
        }
    }
    /// Points out the place nearest the mouse, on the screen it's on now.
    fn carry(&mut self) {
        if let Some(screen) = wheelai_platform::mouse_screen()
            && self.carrying()
        {
            self.carry_over(screen)
        }
    }
    fn carry_over(&mut self, screen: Screen) {
        let near = nearest(&screen);
        let was = &self.overlays.carry;
        let moved = (was.over.origin, was.over.size) != (screen.origin, screen.size);
        if !moved && was.near == Some(near) {
            return;
        }
        let appearance = self.settings.appearance.clone();
        for (side, o) in &was.places {
            if moved {
                o.set_placement(Some(place(*side, &screen.taken, EASE)))
            }
            let (near, appearance) = (*side == near, appearance.clone());
            o.update(move |p, tx| {
                if !moved {
                    tx.animated()
                }
                *p = Place { appearance, near }
            })
        }
        self.overlays.carry.near = Some(near);
        self.overlays.carry.over = screen
    }
    /// Lets go of the bubble: it settles in the nearest place, or goes back when the drag was
    /// cancelled. A press on it that went nowhere only gives the keyboard back.
    fn put_down(&mut self, keep: bool) {
        wheelai_platform::return_keys();
        let Some(near) = self.overlays.carry.near else {
            return;
        };
        self.let_go();
        if keep && near != self.side() {
            self.change(|p| p.bubble = near.name().into())
        }
        self.move_bubble()
    }
    /// Ends a drag, if there is one. The bubble's window is put back in its place once hidden.
    pub(super) fn let_go(&mut self) {
        if self.overlays.carry.near.take().is_none() {
            return;
        }
        for (_, o) in &self.overlays.carry.places {
            o.fade_out(FADE)
        }
        if let Some(o) = &self.overlays.bubble {
            o.set_follow_pointer(false);
            o.after_hidden(|p, _| p.app.update(|s, _| s.land()))
        }
    }
    /// Shows the bubble in its place after the side changed: it's gone for a moment, rather than
    /// jumping there.
    fn move_bubble(&mut self) {
        // A message starts its time over, so there's time to see it land. Undo's keeps running.
        if self.stage != Stage::Done {
            self.since = Instant::now()
        }
        if let Some(o) = &self.overlays.bubble {
            o.fade_out(HOP);
            o.after_hidden(|p, _| p.app.update(|s, _| s.land()))
        }
    }
    fn land(&mut self) {
        if self.carrying() {
            return;
        }
        let (side, place) = (self.side(), self.bubble_place());
        let Some(o) = &self.overlays.bubble else {
            return;
        };
        o.set_placement(Some(place));
        o.update(move |p, _| p.side = side);
        if on_wheel(self.stage) == Some(false) {
            o.show()
        }
    }
    /// Settings chose a side: the bubble shows there, saying so when it has nothing else to say.
    pub fn choose_side(&mut self, name: &str) {
        self.change(|p| p.bubble = name.into());
        match self.stage {
            Stage::Hidden => self.message("I'll show up here"),
            s if on_wheel(s) == Some(false) => self.move_bubble(),
            _ => {}
        }
    }
}

/// A place the bubble can go, outlined while it's dragged and filled when it's the nearest.
#[derive(Default)]
struct Place {
    appearance: String,
    near: bool,
}
fn view(s: &Place, cx: &mut Cx<Place>) -> El {
    let p = ui::for_system(ui::paint(&s.appearance, cx.system_dark()), cx);
    let (fill, line, scale) = if s.near {
        (mint().alpha(0.55), mint(), 1.06)
    } else {
        (p.t.bg.alpha(0.6), p.t.text_secondary, 1.)
    };
    col().w_full().h_full().center().a11y_hidden().child(
        el().size(WIDE, PILL)
            .radius(PILL / 2.)
            .fill(fill)
            .border(2., line)
            .scale(scale),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(mouse: (f32, f32)) -> Screen {
        Screen {
            mouse,
            size: (1800., 1169.),
            origin: (0, 0),
            taken: Taken {
                top: 33.,
                bottom: 84.,
                ..Default::default()
            },
        }
    }
    #[test]
    fn a_drop_goes_to_the_nearest_place() {
        for (at, side) in [
            ((900., 1100.), Side::Bottom),
            ((900., 10.), Side::Top),
            ((5., 584.), Side::Left),
            ((1795., 584.), Side::Right),
            // Away from the middle, the nearest place still wins.
            ((200., 300.), Side::Left),
            ((1600., 900.), Side::Right),
            ((700., 250.), Side::Top),
            ((1100., 900.), Side::Bottom),
        ] {
            assert_eq!(nearest(&screen(at)), side, "{at:?}")
        }
    }
    #[test]
    fn places_match_where_the_bubble_shows() {
        let s = screen((0., 0.));
        for side in Side::ALL {
            let OverlayPlacement::Edge { margin, .. } = place(side, &s.taken, ROOM) else {
                panic!("not on an edge")
            };
            let taken = if cfg!(windows) {
                side.taken(&s.taken)
            } else {
                0.
            };
            let (x, y) = spot(side, &s);
            let from_edge = match side {
                Side::Bottom => s.size.1 - y - PILL / 2.,
                Side::Top => y - PILL / 2.,
                Side::Left => x - WIDE / 2.,
                Side::Right => s.size.0 - x - WIDE / 2.,
            };
            assert_eq!(from_edge, taken + margin + ROOM, "{side:?}")
        }
    }
    #[test]
    fn a_dropped_bubble_stays_on_its_side() {
        let (mut s, dir) = crate::native_tests::scratch_state();
        let file = dir.path().join("preferences.json");
        s.stage = Stage::Done;
        s.pick_up([100., 80.]);
        assert!(s.carrying());
        s.carry_over(screen((5., 584.)));
        s.put_down(true);
        assert!(!s.carrying());
        assert_eq!(s.side(), Side::Left);
        assert_eq!(Preferences::load(&file).unwrap().bubble, "Left");
        // A cancelled drag, or one the bubble went away under, changes nothing.
        s.pick_up([100., 80.]);
        s.carry_over(screen((900., 10.)));
        s.put_down(false);
        assert_eq!(s.side(), Side::Left);
        s.pick_up([100., 80.]);
        s.carry_over(screen((900., 10.)));
        s.hide();
        assert!(!s.carrying());
        s.put_down(true);
        assert_eq!(s.side(), Side::Left);
    }
    #[test]
    fn a_held_bubble_waits() {
        let (mut s, _dir) = crate::native_tests::scratch_state();
        let old = Instant::now() - Duration::from_secs(60);
        s.settings.floating = false;
        (s.stage, s.since) = (Stage::Note, old);
        s.pick_up([100., 80.]);
        s.tick();
        assert_eq!(s.stage, Stage::Note);
        s.put_down(true);
        s.tick();
        assert_eq!(s.stage, Stage::Note, "it left before it could be seen");
        s.since = old;
        s.tick();
        assert_eq!(s.stage, Stage::Hidden);
        // The wheel can't be dragged.
        s.stage = Stage::Picking;
        s.pick_up([100., 80.]);
        assert!(!s.carrying());
    }
}
