//! Orbit's parts, drawn from vectors on a 200-unit grid: wedges, face, eyes and party marks.
use super::moves::{BLOOM, TWINKLE};
use super::{Cheer, Mood, coral, cream, gold, ink};
use rune::shape::LineCap;
use rune::{Color, El, LoopSpec, Sequence, Shape, Spring, SpringPair, Transition, el, oklch};

/// A drawing layer covering the whole Orbit, drawn on the 200-unit grid.
pub(super) fn layer(s: f32) -> El {
    el().absolute(0., 0.).size(s, s).a11y_hidden()
}
pub(super) fn art() -> Shape {
    Shape::new().view_box(200., 200.)
}
pub(super) fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    format!(
        "M{} {cy}A{rx} {ry} 0 1 0 {} {cy}A{rx} {ry} 0 1 0 {} {cy}Z",
        cx - rx,
        cx + rx,
        cx - rx
    )
}
/// The top wedge, `half` degrees either side of straight up, softened like the logo's.
pub(super) fn wedge(outer: f32, inner: f32, half: f32, c: Color, u: f32) -> Shape {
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
pub(super) fn mouth(mood: Mood, u: f32) -> Shape {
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
pub(super) fn eyes(mood: Mood, cheer: Cheer, still: bool, s: f32, u: f32) -> El {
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
            let closed = || layer(s).shape(shut());
            crate::beat::blink(eyes, layer(s).shape(open(rx, ry)), closed)
        }
    }
}
/// A question mark, inside the round plate, which a close-up clips to.
pub(super) fn question(u: f32) -> Shape {
    let mark = "M65 59Q65 51 72 51Q79 51 79 58Q79 63 72 66V69M72 75.5V76";
    art()
        .stroke_svg(mark, 8.5 * u, LineCap::Round, cream())
        .stroke_svg(mark, 3.8 * u, LineCap::Round, ink())
}
/// A drop of sweat.
pub(super) fn sweat() -> Shape {
    art().fill_svg("M131 68q-7 10 0 15q7-5 0-15Z", oklch(0.78, 0.12, 240.))
}
/// The z's of someone asleep.
pub(super) fn snore(u: f32) -> Shape {
    art()
        .stroke_svg("M105 74h8l-8 9h8", 2.6 * u, LineCap::Round, ink())
        .stroke_svg("M116 65h5l-5 6h5", 2. * u, LineCap::Round, ink())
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
pub(super) fn sparkles(s: f32, u: f32, close: bool) -> El {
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
    twinkle(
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
pub(super) fn hearts(s: f32, u: f32) -> El {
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
    twinkle(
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
    )
    .transition(
        Transition::scale(0.3)
            .combined(Transition::opacity())
            .springs(SpringPair::new(BLOOM, Spring::new(0.16, 0.))),
    )
    .enter_delay(0.3)
}
/// Marks that twinkle for as long as a celebration lasts, which is a few seconds.
fn twinkle(s: f32, shape: Shape) -> El {
    layer(s)
        .shape(shape)
        .looping(LoopSpec::sequence(Sequence::new(TWINKLE).repeating()))
}
