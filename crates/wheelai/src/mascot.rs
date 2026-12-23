//! Orbit, WheelAI's mascot and logo: the action wheel with a face. Drawn from vector parts in
//! Orbit's own colours, so its wedges, face and eyes move on their own at any size.
use rune::{Beat, Color, El, LoopSpec, Sequence, Shape, Spring, SpringPair, Transition, el, oklch};
use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::atomic::{AtomicU8, Ordering};

mod art;
mod moves;
use art::*;
use moves::*;

pub fn ink() -> Color {
    oklch(0.29, 0.042, 224.)
}
pub fn mint() -> Color {
    oklch(0.85, 0.1, 177.)
}
pub fn cream() -> Color {
    oklch(0.97, 0.03, 84.)
}
pub fn coral() -> Color {
    oklch(0.76, 0.143, 31.)
}
fn gold() -> Color {
    oklch(0.87, 0.15, 85.)
}

/// How Orbit feels, which sets its face and how it moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    /// Ready: blinks now and then.
    Idle,
    /// While an action runs: its coral wedge hops round the ring.
    Thinking,
    /// The text was replaced or copied: a spin, a bounce and sparkles.
    Happy,
    /// Something didn't work: a wobble, a worried face and a drop of sweat.
    Oops,
    /// WheelAI is paused.
    Sleepy,
    /// Nothing went wrong, but there's nothing to do yet: a tilt and a question mark.
    Puzzled,
}
/// How much Orbit moves, from Settings. Every Orbit follows it, so it's kept here rather than
/// passed to each one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Personality {
    /// Celebrates each action in its own way, blinks and answers taps.
    Lively,
    /// Shows how it feels with a gentle nod: no spins, wobbles, sparkles or hearts.
    Calm,
    /// Its face changes but it holds still, except the wedge that shows work in progress.
    Minimal,
}
static PERSONALITY: AtomicU8 = AtomicU8::new(0);
/// Sets how much every Orbit moves, from the preference's name.
pub fn set_personality(name: &str) {
    let n = match name {
        "Calm" => 1,
        "Minimal" => 2,
        _ => 0,
    };
    PERSONALITY.store(n, Ordering::Relaxed)
}
pub fn personality() -> Personality {
    match PERSONALITY.load(Ordering::Relaxed) {
        1 => Personality::Calm,
        2 => Personality::Minimal,
        _ => Personality::Lively,
    }
}
/// Minimal asks the whole window for reduced motion, as the system's own setting does: pages
/// and panels appear in place instead of sliding. Rune already follows the system setting.
pub fn settle<S>(cx: &mut rune::Cx<S>) {
    if personality() == Personality::Minimal {
        cx.reduced_motion(true)
    }
}
/// How Orbit acts out a finished action while [`Mood::Happy`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cheer {
    /// A spin and a bounce.
    Spin,
    /// A bounce and a wink.
    Wink,
    /// A spin and a hop.
    Hop,
    /// Squashes down and springs back, for text that got shorter.
    Squish,
    /// Puffs up, for text that got longer.
    Puff,
    /// Two firm nods, for fixes.
    Nod,
    /// A bounce with hearts, for a friendlier tone.
    Hearts,
    /// Tips over and snaps upright, for a sharper tone.
    Straighten,
    /// Two quick turns, for another language.
    Globe,
}

/// An Orbit to draw: build one with [`orbit`], then place it with [`Orbit::el`].
pub struct Orbit {
    size: f32,
    mood: Mood,
    /// The ink plate's corner radius as a fraction of the size, or no plate.
    corner: Option<f32>,
    /// Where the coral wedge points, clockwise from the top, unwrapped so it turns the short way.
    turn: f32,
    /// How many wedges ring the face: 8 for the logo, one per place on the wheel.
    wedges: usize,
    gaze: Option<f32>,
    bloom: bool,
    nudge: Option<usize>,
    boop: u32,
    zoom: f32,
    cheer: Cheer,
}
/// Orbit on a round ink plate, its coral wedge where the logo has it.
pub fn orbit(size: f32, mood: Mood) -> Orbit {
    Orbit {
        size,
        mood,
        corner: Some(0.5),
        turn: FRAC_PI_4,
        wedges: 8,
        gaze: None,
        bloom: false,
        nudge: None,
        boop: 0,
        zoom: 1.,
        cheer: Cheer::Spin,
    }
}
impl Orbit {
    /// On a rounded square plate, like the app icon.
    pub fn square(mut self) -> Self {
        self.corner = Some(0.24);
        self
    }
    /// With no plate, for a surface that is already ink.
    pub fn bare(mut self) -> Self {
        self.corner = None;
        self
    }
    /// Points the coral wedge, springing round when it changes.
    pub fn turn(mut self, turn: f32) -> Self {
        self.turn = turn;
        self
    }
    /// Rings the face with `n` wedges, evenly spaced from the top, one for each place on the
    /// wheel. Orbit is drawn with 8 everywhere else.
    pub fn wedges(mut self, n: usize) -> Self {
        self.wedges = n.max(1);
        self
    }
    /// Looks towards an angle, clockwise from the top.
    pub fn gaze(mut self, angle: f32) -> Self {
        self.gaze = Some(angle);
        self
    }
    /// Opens wedge by wedge, clockwise from the top, when it appears.
    pub fn bloom(mut self) -> Self {
        self.bloom = true;
        self
    }
    /// Pops the coral wedge outwards whenever `pick` changes.
    pub fn nudge(mut self, pick: usize) -> Self {
        self.nudge = Some(pick);
        self
    }
    /// Plays the mood's moment again whenever `count` changes.
    pub fn boop(mut self, count: u32) -> Self {
        self.boop = count;
        self
    }
    /// Zooms in on the face, with the wedges' tips round the rim, so Orbit's expression reads
    /// at sizes where the whole wheel would hide it.
    pub fn close_up(mut self) -> Self {
        self.zoom = 1.65;
        self
    }
    /// How to celebrate while happy.
    pub fn cheer(mut self, cheer: Cheer) -> Self {
        self.cheer = cheer;
        self
    }
    pub fn el(self) -> El {
        let s = self.size;
        let d = self.drawing();
        let mut root = el().size(s, s);
        if let Some(r) = self.corner {
            root = root.child(layer(s).radius(s * r).fill(ink()));
            if self.zoom > 1. {
                root = root.clip_rounded(s * r)
            }
        }
        let body = layer(d.a)
            .absolute((s - d.a) / 2., (s - d.a) / 2.)
            .key(format!("body-{:?}-{}", self.mood, self.boop))
            .transition(Transition::asymmetric(
                Transition::opacity(),
                Transition::none(),
            ))
            .child(self.ring(d))
            .child(self.face(d));
        root.child(self.act(body, d))
    }
    fn drawing(&self) -> Drawing {
        // Larger than the plate when zoomed in on the face.
        let a = self.size * self.zoom;
        let (lively, still) = match personality() {
            Personality::Lively => (true, false),
            Personality::Calm => (false, false),
            Personality::Minimal => (false, true),
        };
        Drawing {
            a,
            u: a / 200.,
            lively,
            still,
            // Calm and Minimal nod (or, still, just smile) whatever the action.
            cheer: if lively { self.cheer } else { Cheer::Nod },
        }
    }
    /// The wedges, with the coral one that shows what's picked.
    fn ring(&self, d: Drawing) -> El {
        let Drawing { a, u, .. } = d;
        let mut ring = layer(a).key("ring");
        if self.mood == Mood::Happy {
            let spin = match d.cheer {
                Cheer::Spin | Cheer::Hop => Some(SPIN),
                Cheer::Globe => Some(SPIN_TWICE),
                _ => None,
            };
            if let Some(spin) = spin {
                ring = ring.looping(LoopSpec::sequence(Sequence::new(spin)))
            }
        }
        let (n, half) = (self.wedges, spread(self.wedges));
        for k in 0..n {
            let mut w = layer(a)
                .key(format!("wedge-{k}"))
                .rotate(angle(k, n))
                .shape(wedge(76., 54., half, mint(), u));
            if self.bloom && !d.still {
                w = w
                    .transition(
                        Transition::scale(0.5)
                            .combined(Transition::opacity())
                            .springs(SpringPair::new(BLOOM, Spring::new(0.16, 0.))),
                    )
                    .enter_delay(0.02 + 0.022 * k as f32)
            }
            ring = ring.child(w)
        }
        // Asleep, nothing is picked.
        if self.mood == Mood::Sleepy {
            return ring;
        }
        let mut pick = layer(a)
            .key(format!("pop-{}", self.nudge.unwrap_or(0)))
            .transition(Transition::none())
            .shape(wedge(77.5, 52.5, half + 1.2, coral(), u));
        if self.mood == Mood::Thinking {
            pick = pick.looping(LoopSpec::sequence(Sequence::new(HOP).repeating()).essential(true))
        } else if self.nudge.is_some() {
            pick = pick.looping(LoopSpec::sequence(Sequence::new(POP).release()))
        }
        ring.child(
            layer(a)
                .key("pick")
                .rotate(self.turn)
                .rotate_motion(TRAVEL)
                .child(pick),
        )
    }
    /// The face, leaning towards what Orbit looks at, its eyes further than the rest.
    fn face(&self, d: Drawing) -> El {
        let Drawing { a, u, .. } = d;
        let mood = self.mood;
        let (gx, gy) = match (self.gaze, mood) {
            (Some(a), _) => (a.sin(), -a.cos()),
            (None, Mood::Thinking) => (0.6, -0.8),
            (None, Mood::Puzzled) => (-0.5, -0.85),
            _ => (0., 0.),
        };
        layer(a)
            .key("face")
            .offset(gx * 1.6 * u, gy * 1.6 * u)
            .offset_motion(LOOK)
            .child(
                layer(a).shape(
                    art()
                        .fill_svg(&ellipse(100., 100., 41., 41.), cream())
                        .fill_svg(&ellipse(75., 110., 6.5, 4.), coral().alpha(0.6))
                        .fill_svg(&ellipse(125., 110., 6.5, 4.), coral().alpha(0.6)),
                ),
            )
            .child(
                layer(a)
                    .key(format!("mouth-{mood:?}"))
                    .shape(mouth(mood, u)),
            )
            .child(
                eyes(mood, d.cheer, d.still, a, u)
                    .offset(gx * 4.5 * u, gy * 4.5 * u)
                    .offset_motion(LOOK),
            )
    }
    /// Moves the whole of Orbit as its mood has it, with the mood's mark beside it.
    fn act(&self, body: El, d: Drawing) -> El {
        let Drawing {
            a,
            u,
            lively,
            still,
            cheer,
        } = d;
        match self.mood {
            Mood::Idle => body,
            Mood::Happy if still => body,
            Mood::Happy if !lively => body.looping(LoopSpec::sequence(Sequence::new(NOD))),
            Mood::Happy => {
                let beats = match cheer {
                    Cheer::Hop => HOP_UP,
                    Cheer::Squish => SQUISH,
                    Cheer::Puff => PUFF,
                    Cheer::Nod => NOD,
                    Cheer::Straighten => STRAIGHTEN,
                    _ => BOUNCE,
                };
                body.looping(LoopSpec::sequence(Sequence::new(beats)))
                    .child(if cheer == Cheer::Hearts {
                        hearts(a, u)
                    } else {
                        sparkles(a, u, self.zoom > 1.)
                    })
            }
            Mood::Puzzled => wiggle(body, lively, TILT).child(cue(a, question(u), PONDER, still)),
            Mood::Oops => wiggle(body, lively, WOBBLE).child(cue(a, sweat(), DRIP, still)),
            Mood::Thinking if still => body,
            Mood::Thinking => body.looping(LoopSpec::sequence(Sequence::new(BREATHE).repeating())),
            Mood::Sleepy => body.child(cue(a, snore(u), DOZE, still)),
        }
    }
}
/// What every part of one drawing shares.
#[derive(Clone, Copy)]
struct Drawing {
    /// The drawing's size, in points.
    a: f32,
    /// Points per unit of Orbit's 200-unit drawing; strokes are given in points.
    u: f32,
    /// Whether it may spin, wobble and sparkle, and whether it holds still.
    lively: bool,
    still: bool,
    cheer: Cheer,
}

/// Where place `i` of `n` sits round the wheel, clockwise from the top, in radians.
pub fn angle(i: usize, n: usize) -> f32 {
    TAU / n.max(1) as f32 * i as f32
}
/// Half a wedge's width, in degrees, when `n` share the ring: a third of the room each has, as
/// the logo's 8 have, but no wider than the logo's would be at 6, so a few wedges stay wedges.
fn spread(n: usize) -> f32 {
    (120. / n.max(1) as f32).min(20.)
}
/// The coral wedge's turn for place `i` of `n`, unwrapped from `turn` so it goes the short way
/// round.
pub fn turn_to(turn: f32, i: usize, n: usize) -> f32 {
    let delta = (angle(i, n) - turn).rem_euclid(TAU);
    turn + if delta > TAU / 2. { delta - TAU } else { delta }
}
/// Plays `beats` on the body only when Orbit is lively.
fn wiggle(body: El, lively: bool, beats: &'static [Beat]) -> El {
    if lively {
        body.looping(LoopSpec::sequence(Sequence::new(beats)))
    } else {
        body
    }
}
/// A mark beside Orbit (a question mark, a drop, the z's) that stirs every few seconds unless
/// `still`. Its beats start and end fully shown, so it stays while Orbit rests.
fn cue(s: f32, shape: Shape, beats: &'static [Beat], still: bool) -> El {
    let mark = layer(s).shape(shape);
    if still {
        mark
    } else {
        crate::beat::stir(mark, beats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coral_wedge_turns_the_short_way() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(close(turn_to(0., 1, 8), FRAC_PI_4));
        // From the top to the last wedge is one step back, not seven forward.
        assert!(close(turn_to(0., 7, 8), -FRAC_PI_4));
        // Unwrapped turns keep going round.
        assert!(close(turn_to(TAU - FRAC_PI_4, 0, 8), TAU));
        // Any number of places the wheel can have: one step back from the top is the last, a
        // place's width away.
        for n in 3..=9 {
            let step = TAU / n as f32;
            assert!(close(turn_to(0., n - 1, n), -step));
            assert!(close(angle(n - 1, n) + step, TAU));
        }
    }
    #[test]
    fn wedges_share_the_ring_and_keep_a_gap() {
        // The logo's 8 are 30° wide with 15° between.
        assert_eq!(spread(8), 15.);
        for n in 1..=9 {
            let room = 360. / n as f32;
            assert!(spread(n) * 2. < room * 0.75, "{n}");
        }
        assert_eq!(spread(3), spread(6));
    }
}
