//! How Orbit moves: the springs it follows and the beats of each mood and celebration.
use rune::{Beat, Easing, Spring};
use std::f32::consts::{FRAC_PI_4, TAU};

/// How the coral wedge travels round the ring.
pub(super) const TRAVEL: Spring = Spring::new(0.3, 0.1);
/// How the eyes and face follow what Orbit looks at.
pub(super) const LOOK: Spring = Spring::new(0.4, 0.15);
pub(super) const BLOOM: Spring = Spring::new(0.42, 0.22);
pub(super) const STEP: f32 = FRAC_PI_4;
/// The coral wedge hops a wedge at a time, all the way round.
pub(super) const HOP: &[Beat] = &[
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
pub(super) const POP: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.1).scale(1.07).easing(Easing::EASE_OUT),
    Beat::new(0.34).scale(1.),
];
pub(super) const SPIN: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.85).rotate(TAU).easing(Easing::ENTER),
];
pub(super) const SPIN_TWICE: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(1.1).rotate(2. * TAU).easing(Easing::ENTER),
];
pub(super) const HOP_UP: &[Beat] = &[
    Beat::new(0.).scale(0.85),
    Beat::new(0.18)
        .translate(0., -7.)
        .scale(1.05)
        .easing(Easing::EASE_OUT),
    Beat::new(0.36).translate(0., 0.).scale(0.97),
    Beat::new(0.5).translate(0., -2.),
    Beat::new(0.62),
];
pub(super) const SQUISH: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.14)
        .scale(0.74)
        .translate(0., 3.)
        .easing(Easing::EASE_OUT),
    Beat::new(0.34).scale(1.08),
    Beat::new(0.5).scale(0.98),
    Beat::new(0.62),
];
pub(super) const PUFF: &[Beat] = &[
    Beat::new(0.).scale(0.9),
    Beat::new(0.3).scale(1.2).easing(Easing::EASE_OUT),
    Beat::new(0.5).scale(1.16),
    Beat::new(0.72).scale(0.97),
    Beat::new(0.86),
];
pub(super) const NOD: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.12).translate(0., 3.5).easing(Easing::EASE_OUT),
    Beat::new(0.26),
    Beat::new(0.38).translate(0., 3.5).easing(Easing::EASE_OUT),
    Beat::new(0.54),
];
pub(super) const STRAIGHTEN: &[Beat] = &[
    Beat::new(0.).rotate(-0.3).scale(0.92),
    Beat::new(0.16).rotate(-0.3).scale(0.92),
    Beat::new(0.3)
        .rotate(0.05)
        .scale(1.06)
        .easing(Easing::EASE_OUT),
    Beat::new(0.44).rotate(0.).scale(1.),
];
/// Tips to one side and holds it, as if wondering.
pub(super) const TILT: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.3).rotate(-0.16).easing(Easing::EASE_OUT),
];
pub(super) const PONDER: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.85).translate(0., -1.5),
    Beat::new(1.7),
];
pub(super) const BOUNCE: &[Beat] = &[
    Beat::new(0.).scale(0.8),
    Beat::new(0.22).scale(1.12).easing(Easing::EASE_OUT),
    Beat::new(0.4).scale(0.96),
    Beat::new(0.56).scale(1.),
];
pub(super) const WOBBLE: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.07).rotate(-0.22),
    Beat::new(0.17).rotate(0.2),
    Beat::new(0.27).rotate(-0.14),
    Beat::new(0.37).rotate(0.08),
    Beat::new(0.5).rotate(0.),
];
pub(super) const BREATHE: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.8).scale(0.95),
    Beat::new(1.6).scale(1.),
];
pub(super) const TWINKLE: &[Beat] = &[
    Beat::new(0.),
    Beat::new(0.6).opacity(0.45).scale(0.75),
    Beat::new(1.2),
];
pub(super) const DRIP: &[Beat] = &[
    Beat::new(0.),
    Beat::new(1.3),
    Beat::new(1.7).opacity(0.),
    Beat::new(2.3).opacity(0.).scale(0.6),
    Beat::new(2.6),
];
pub(super) const DOZE: &[Beat] = &[Beat::new(0.), Beat::new(1.).opacity(0.25), Beat::new(2.)];
