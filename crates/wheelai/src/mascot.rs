//! Orbit, WheelAI's mascot and logo: the action wheel with a face. Drawn from vector parts in
//! Orbit's own colours, so its wedges, face and eyes move on their own at any size.
use rune::shape::LineCap;
use rune::{
    Beat, Color, Easing, El, LoopSpec, Sequence, Shape, Spring, SpringPair, Transition, el, oklch,
};
use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::atomic::{AtomicU8, Ordering};

pub fn ink() -> Color {
    oklch(0.29, 0.042, 224.)
}
pub fn mint() -> Color {
    oklch(0.85, 0.1, 177.)
}
fn cream() -> Color {
    oklch(0.97, 0.03, 84.)
}
pub fn coral() -> Color {
    oklch(0.76, 0.143, 31.)
}
fn gold() -> Color {
    oklch(0.87, 0.15, 85.)
}
fn sky() -> Color {
    oklch(0.78, 0.12, 240.)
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
        let (s, mood) = (self.size, self.mood);
        // The drawing's size: larger than the plate when zoomed in on the face.
        let a = s * self.zoom;
        // Points per unit of Orbit's 200-unit drawing; strokes are given in points.
        let u = a / 200.;
        let mut root = el().size(s, s);
        if let Some(r) = self.corner {
            root = root.child(layer(s).radius(s * r).fill(ink()));
            if self.zoom > 1. {
                root = root.clip_rounded(s * r)
            }
        }
        let mut ring = layer(a).key("ring");
        let (lively, still) = match personality() {
            Personality::Lively => (true, false),
            Personality::Calm => (false, false),
            Personality::Minimal => (false, true),
        };
        // Calm and Minimal nod (or, still, just smile) whatever the action.
        let cheer = if lively { self.cheer } else { Cheer::Nod };
        if mood == Mood::Happy {
            let spin = match cheer {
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
            if self.bloom && !still {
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
        let mut pick = layer(a)
            .key(format!("pop-{}", self.nudge.unwrap_or(0)))
            .transition(Transition::none())
            .shape(wedge(77.5, 52.5, half + 1.2, coral(), u));
        if mood == Mood::Thinking {
            pick = pick.looping(LoopSpec::sequence(Sequence::new(HOP).repeating()).essential(true))
        } else if self.nudge.is_some() {
            pick = pick.looping(LoopSpec::sequence(Sequence::new(POP).release()))
        }
        // Asleep, nothing is picked.
        if mood != Mood::Sleepy {
            ring = ring.child(
                layer(a)
                    .key("pick")
                    .rotate(self.turn)
                    .rotate_motion(TRAVEL)
                    .child(pick),
            )
        }
        let (gx, gy) = match (self.gaze, mood) {
            (Some(a), _) => (a.sin(), -a.cos()),
            (None, Mood::Thinking) => (0.6, -0.8),
            (None, Mood::Puzzled) => (-0.5, -0.85),
            _ => (0., 0.),
        };
        let face = layer(a)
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
                eyes(mood, cheer, still, a, u)
                    .offset(gx * 4.5 * u, gy * 4.5 * u)
                    .offset_motion(LOOK),
            );
        let body = layer(a)
            .absolute((s - a) / 2., (s - a) / 2.)
            .key(format!("body-{mood:?}-{}", self.boop))
            .transition(Transition::asymmetric(
                Transition::opacity(),
                Transition::none(),
            ))
            .child(ring)
            .child(face);
        let body = match mood {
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
            Mood::Puzzled => wiggle(body, lively, TILT).child(cue(
                a,
                {
                    // Inside the round plate, which a close-up clips to.
                    let mark = "M65 59Q65 51 72 51Q79 51 79 58Q79 63 72 66V69M72 75.5V76";
                    art()
                        .stroke_svg(mark, 8.5 * u, LineCap::Round, cream())
                        .stroke_svg(mark, 3.8 * u, LineCap::Round, ink())
                },
                PONDER,
                still,
            )),
            Mood::Oops => wiggle(body, lively, WOBBLE).child(cue(
                a,
                art().fill_svg("M131 68q-7 10 0 15q7-5 0-15Z", sky()),
                DRIP,
                still,
            )),
            Mood::Thinking if still => body,
            Mood::Thinking => body.looping(LoopSpec::sequence(Sequence::new(BREATHE).repeating())),
            Mood::Sleepy => body.child(cue(
                a,
                art()
                    .stroke_svg("M105 74h8l-8 9h8", 2.6 * u, LineCap::Round, ink())
                    .stroke_svg("M116 65h5l-5 6h5", 2. * u, LineCap::Round, ink()),
                DOZE,
                still,
            )),
            Mood::Idle => body,
        };
        root.child(body)
    }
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
/// A drawing layer covering the whole Orbit, drawn on the 200-unit grid.
fn layer(s: f32) -> El {
    el().absolute(0., 0.).size(s, s).a11y_hidden()
}
fn art() -> Shape {
    Shape::new().view_box(200., 200.)
}
fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    format!(
        "M{} {cy}A{rx} {ry} 0 1 0 {} {cy}A{rx} {ry} 0 1 0 {} {cy}Z",
        cx - rx,
        cx + rx,
        cx - rx
    )
}
/// The top wedge, `half` degrees either side of straight up, softened like the logo's.
fn wedge(outer: f32, inner: f32, half: f32, c: Color, u: f32) -> Shape {
    let at = |r: f32, a: f32| (100. + r * a.sin(), 100. - r * a.cos());
    let h = half.to_radians();
    let (a, b, c2, d) = (at(outer, -h), at(outer, h), at(inner, h), at(inner, -h));
    let path = format!(
        "M{} {}A{outer} {outer} 0 0 1 {} {}L{} {}A{inner} {inner} 0 0 0 {} {}Z",
        a.0, a.1, b.0, b.1, c2.0, c2.1, d.0, d.1
    );
    art()
        .fill_svg(&path, c)
        .stroke_svg(&path, 8. * u, LineCap::Round, c)
}
fn mouth(mood: Mood, u: f32) -> Shape {
    let line = |d: &str, w: f32| art().stroke_svg(d, w * u, LineCap::Round, ink());
    match mood {
        Mood::Idle => line("M96 111Q100 114.5 104 111", 3.),
        Mood::Thinking => line("M97 112L105 111", 3.),
        Mood::Happy => {
            let d = "M94 108Q100 108 106 108Q105 117 100 117Q95 117 94 108Z";
            art()
                .fill_svg(d, ink())
                .stroke_svg(d, 2. * u, LineCap::Round, ink())
        }
        Mood::Oops => line("M94 113Q97 110 100 113Q103 116 106 113", 2.8),
        Mood::Sleepy => art().fill_svg(&ellipse(100., 113., 3., 3.6), ink()),
        Mood::Puzzled => line("M95 113.5Q100 111 105 112", 3.),
    }
}
/// Plays `beats` on the body only when Orbit is lively.
fn wiggle(body: El, lively: bool, beats: &'static [Beat]) -> El {
    if lively {
        body.looping(LoopSpec::sequence(Sequence::new(beats)))
    } else {
        body
    }
}
fn eyes(mood: Mood, cheer: Cheer, still: bool, s: f32, u: f32) -> El {
    let shut = || {
        art().stroke_svg(
            "M79 98Q86 103 93 98M107 98Q114 103 121 98",
            3.2 * u,
            LineCap::Round,
            ink(),
        )
    };
    let open = |rx: f32, ry: f32| {
        let mut a = art();
        for cx in [86., 114.] {
            a = a
                .fill_svg(&ellipse(cx, 97., rx, ry), ink())
                .fill_svg(&ellipse(cx + 2.6, 93.4, 2.9, 2.9), Color::WHITE)
                .fill_svg(&ellipse(cx - 2.4, 100.6, 1.3, 1.3), Color::WHITE)
        }
        a
    };
    let eyes = layer(s).key(format!("eyes-{mood:?}"));
    match mood {
        // One eye open and one happy arc.
        Mood::Happy if cheer == Cheer::Wink => eyes.shape(
            art()
                .fill_svg(&ellipse(86., 97., 7.4, 9.), ink())
                .fill_svg(&ellipse(88.6, 93.4, 2.9, 2.9), Color::WHITE)
                .stroke_svg("M107 99Q114 89 121 99", 3.6 * u, LineCap::Round, ink()),
        ),
        Mood::Happy => eyes.shape(art().stroke_svg(
            "M79 99Q86 89 93 99M107 99Q114 89 121 99",
            3.6 * u,
            LineCap::Round,
            ink(),
        )),
        Mood::Sleepy => eyes.shape(shut()),
        _ => {
            let (rx, ry) = if mood == Mood::Oops {
                (7., 8.)
            } else {
                (7.4, 9.)
            };
            if still {
                return eyes.shape(open(rx, ry));
            }
            let blink = |b: &'static [Beat]| LoopSpec::sequence(Sequence::new(b).repeating());
            eyes.child(layer(s).shape(open(rx, ry)).looping(blink(BLINK_OPEN)))
                .child(layer(s).shape(shut()).looping(blink(BLINK_SHUT)))
        }
    }
}
/// Marks drawn in `c` with a cream outline, so they read on the wedges.
fn haloed(paths: &[String], c: Color, u: f32) -> Shape {
    let mut a = art();
    for d in paths {
        a = a.stroke_svg(d, 5. * u, LineCap::Round, cream())
    }
    for d in paths {
        a = a.fill_svg(d, c)
    }
    a
}
/// Gold sparkles that pop in after the spin and keep twinkling: round the rim, or on the wedges
/// in a close-up, which hides the rim.
fn sparkles(s: f32, u: f32, close: bool) -> El {
    let star = |cx: f32, cy: f32, r: f32| {
        format!(
            "M{cx} {}Q{} {} {} {cy}Q{} {} {cx} {}Q{} {} {} {cy}Q{} {} {cx} {}Z",
            cy - r,
            cx + r * 0.18,
            cy - r * 0.18,
            cx + r,
            cx + r * 0.18,
            cy + r * 0.18,
            cy + r,
            cx - r * 0.18,
            cy + r * 0.18,
            cx - r,
            cx - r * 0.18,
            cy - r * 0.18,
            cy - r
        )
    };
    cue(
        s,
        if close {
            haloed(
                &[
                    star(64., 58., 12.),
                    star(146., 146., 8.),
                    star(50., 128., 6.),
                ],
                gold(),
                u,
            )
        } else {
            art()
                .fill_svg(&star(160., 34., 12.), gold())
                .fill_svg(&star(178., 62., 6.5), gold())
                .fill_svg(&star(30., 150., 7.), gold())
        },
        TWINKLE,
        false,
    )
    .transition(
        Transition::scale(0.3)
            .combined(Transition::opacity())
            .springs(SpringPair::new(BLOOM, Spring::new(0.16, 0.))),
    )
    .enter_delay(0.35)
}
/// Three coral hearts in place of the sparkles, inside the part a close-up shows.
/// They sit clear of the coral wedge, which points to the top right.
fn hearts(s: f32, u: f32) -> El {
    let heart = |cx: f32, cy: f32, r: f32| {
        format!(
            "M{cx} {}C{} {} {} {} {cx} {}C{} {} {} {} {cx} {}Z",
            cy + r * 0.9,
            cx - r * 1.6,
            cy - r * 0.1,
            cx - r * 0.6,
            cy - r * 1.3,
            cy - r * 0.35,
            cx + r * 0.6,
            cy - r * 1.3,
            cx + r * 1.6,
            cy - r * 0.1,
            cy + r * 0.9
        )
    };
    cue(
        s,
        haloed(
            &[
                heart(63., 60., 11.),
                heart(144., 144., 8.),
                heart(50., 126., 6.),
            ],
            coral(),
            u,
        ),
        TWINKLE,
        false,
    )
    .transition(
        Transition::scale(0.3)
            .combined(Transition::opacity())
            .springs(SpringPair::new(BLOOM, Spring::new(0.16, 0.))),
    )
    .enter_delay(0.3)
}
/// A mood's extra mark, which keeps moving while the mood lasts.
/// A mark beside Orbit (a question mark, a drop, the z's) that moves on its own unless `still`.
/// Each loop starts fully shown: Reduce Motion holds a loop's first pose, so the mark stays.
fn cue(s: f32, shape: Shape, beats: &'static [Beat], still: bool) -> El {
    let mark = layer(s).shape(shape);
    if still {
        mark
    } else {
        mark.looping(LoopSpec::sequence(Sequence::new(beats).repeating()))
    }
}

/// How the coral wedge travels round the ring.
const TRAVEL: Spring = Spring::new(0.3, 0.1);
/// How the eyes and face follow what Orbit looks at.
const LOOK: Spring = Spring::new(0.4, 0.15);
const BLOOM: Spring = Spring::new(0.42, 0.22);
const STEP: f32 = FRAC_PI_4;
/// The coral wedge hops a wedge at a time, all the way round.
const HOP: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.12).rotate(STEP),
    Beat::new(0.2).rotate(STEP).easing(Easing::LINEAR),
    Beat::new(0.32).rotate(2. * STEP),
    Beat::new(0.4).rotate(2. * STEP).easing(Easing::LINEAR),
    Beat::new(0.52).rotate(3. * STEP),
    Beat::new(0.6).rotate(3. * STEP).easing(Easing::LINEAR),
    Beat::new(0.72).rotate(4. * STEP),
    Beat::new(0.8).rotate(4. * STEP).easing(Easing::LINEAR),
    Beat::new(0.92).rotate(5. * STEP),
    Beat::new(1.).rotate(5. * STEP).easing(Easing::LINEAR),
    Beat::new(1.12).rotate(6. * STEP),
    Beat::new(1.2).rotate(6. * STEP).easing(Easing::LINEAR),
    Beat::new(1.32).rotate(7. * STEP),
    Beat::new(1.4).rotate(7. * STEP).easing(Easing::LINEAR),
    Beat::new(1.52).rotate(TAU),
    Beat::new(1.6).rotate(TAU).easing(Easing::LINEAR),
];
const POP: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.1).scale(1.07).easing(Easing::EASE_OUT),
    Beat::new(0.34).scale(1.),
];
const SPIN: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.85).rotate(TAU).easing(Easing::ENTER),
];
const SPIN_TWICE: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(1.1).rotate(2. * TAU).easing(Easing::ENTER),
];
const HOP_UP: &[Beat] = &[
    Beat::new(0.).scale(0.85),
    Beat::new(0.18)
        .translate(0., -7.)
        .scale(1.05)
        .easing(Easing::EASE_OUT),
    Beat::new(0.36).translate(0., 0.).scale(0.97),
    Beat::new(0.5).translate(0., -2.),
    Beat::new(0.62),
];
const SQUISH: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.14)
        .scale(0.74)
        .translate(0., 3.)
        .easing(Easing::EASE_OUT),
    Beat::new(0.34).scale(1.08),
    Beat::new(0.5).scale(0.98),
    Beat::new(0.62),
];
const PUFF: &[Beat] = &[
    Beat::new(0.).scale(0.9),
    Beat::new(0.3).scale(1.2).easing(Easing::EASE_OUT),
    Beat::new(0.5).scale(1.16),
    Beat::new(0.72).scale(0.97),
    Beat::new(0.86),
];
const NOD: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.12).translate(0., 3.5).easing(Easing::EASE_OUT),
    Beat::new(0.26),
    Beat::new(0.38).translate(0., 3.5).easing(Easing::EASE_OUT),
    Beat::new(0.54),
];
const STRAIGHTEN: &[Beat] = &[
    Beat::new(0.).rotate(-0.3).scale(0.92),
    Beat::new(0.16).rotate(-0.3).scale(0.92),
    Beat::new(0.3)
        .rotate(0.05)
        .scale(1.06)
        .easing(Easing::EASE_OUT),
    Beat::new(0.44).rotate(0.).scale(1.),
];
/// Tips to one side and holds it, as if wondering.
const TILT: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.3).rotate(-0.16).easing(Easing::EASE_OUT),
];
const PONDER: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.85).translate(0., -1.5),
    Beat::new(1.7),
];
const BOUNCE: &[Beat] = &[
    Beat::new(0.).scale(0.8),
    Beat::new(0.22).scale(1.12).easing(Easing::EASE_OUT),
    Beat::new(0.4).scale(0.96),
    Beat::new(0.56).scale(1.),
];
const WOBBLE: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.07).rotate(-0.22),
    Beat::new(0.17).rotate(0.2),
    Beat::new(0.27).rotate(-0.14),
    Beat::new(0.37).rotate(0.08),
    Beat::new(0.5).rotate(0.),
];
const BREATHE: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.8).scale(0.95),
    Beat::new(1.6).scale(1.),
];
const BLINK_OPEN: &[Beat] = &[
    Beat::new(0.),
    Beat::new(3.9),
    Beat::new(3.96).opacity(0.).easing(Easing::LINEAR),
    Beat::new(4.08).opacity(0.),
    Beat::new(4.14).easing(Easing::LINEAR),
    Beat::new(4.6),
];
const BLINK_SHUT: &[Beat] = &[
    Beat::new(0.).opacity(0.),
    Beat::new(3.9).opacity(0.),
    Beat::new(3.96).easing(Easing::LINEAR),
    Beat::new(4.08),
    Beat::new(4.14).opacity(0.).easing(Easing::LINEAR),
    Beat::new(4.6).opacity(0.),
];
const TWINKLE: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.6).opacity(0.45).scale(0.75),
    Beat::new(1.2),
];
const DRIP: &[Beat] = &[
    Beat::new(0.),
    Beat::new(1.3),
    Beat::new(1.7).opacity(0.),
    Beat::new(2.3).opacity(0.).scale(0.6),
    Beat::new(2.6),
];
const DOZE: &[Beat] = &[Beat::new(0.), Beat::new(1.).opacity(0.25), Beat::new(2.)];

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
