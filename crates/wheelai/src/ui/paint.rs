//! WheelAI's colours: Orbit's palette in light and dark.
use crate::mascot::{cream, ink, mint};
use rune::{
    Color, oklch, oklcha,
    tok::{self, Theme},
};

/// Orbit's hue: the deep teal of its ink, which the neutrals lean towards.
const INK_HUE: f32 = 224.;

#[derive(Clone, Copy)]
pub struct Paint {
    pub t: Theme,
    pub dark: bool,
    /// Focus rings, switches and the selected tab: teal in light, mint in dark.
    pub accent: Color,
    /// Text in the accent colour (links, Orbit's words): a deeper teal in light, which plain
    /// `accent` is too pale for at small sizes.
    pub accent_text: Color,
    /// The one emphasised button and the chosen wheel position: ink in light, mint in dark.
    pub brand: Color,
    /// Text and icons on `brand`.
    pub on_brand: Color,
    pub good: Color,
    pub warn: Color,
    pub danger: Color,
    pub side: Color,
    pub faint: Color,
    /// Whether the overlay's glass is drawn opaque: Windows' transparency effects are off, or a
    /// contrast theme is on.
    pub solid: bool,
    /// Whether a Windows contrast theme is on: only its colours are used, and what a soft fill
    /// shows elsewhere (a button's edge, the chosen one of several) is drawn plainly.
    pub forced: bool,
}
/// The native look for an appearance setting. Set app-wide, it makes macOS draw its own parts
/// (the overlay's frosted glass, menus, carets, text selection, window buttons) to match WheelAI's
/// colours when they differ from the system's light or dark mode.
pub fn scheme(appearance: &str) -> rune::ColorScheme {
    match appearance {
        "Dark" => rune::ColorScheme::Dark,
        "Light" => rune::ColorScheme::Light,
        _ => rune::ColorScheme::System,
    }
}
pub fn paint(appearance: &str, system_dark: bool) -> Paint {
    let dark = match appearance {
        "Dark" => true,
        "Light" => false,
        _ => system_dark,
    };
    let (ink, mint, cream) = (ink(), mint(), cream());
    let mut t = tok::theme(dark);
    if dark {
        t.bg = oklch(0.2, 0.026, INK_HUE);
        t.card = oklch(0.24, 0.03, INK_HUE);
        t.text = oklch(0.97, 0.012, 84.);
        t.text_secondary = oklch(0.72, 0.025, 210.);
        t.card_border = oklcha(1., 0., 0., 0.08);
        t.separator = oklcha(1., 0., 0., 0.07);
        t.control_track = oklcha(1., 0., 0., 0.07);
        t.control_off = oklcha(1., 0., 0., 0.16);
    } else {
        t.bg = oklch(0.985, 0.006, 190.);
        t.card = oklch(1., 0., 0.);
        t.text = ink;
        t.text_secondary = oklch(0.5, 0.03, 222.);
        t.card_border = oklcha(0.3, 0.04, INK_HUE, 0.1);
        t.separator = oklcha(0.3, 0.04, INK_HUE, 0.08);
        t.control_track = oklcha(0.3, 0.04, INK_HUE, 0.055);
        t.control_off = oklcha(0.3, 0.04, INK_HUE, 0.16);
    }
    Paint {
        t,
        dark,
        accent: if dark { mint } else { oklch(0.62, 0.112, 175.) },
        accent_text: if dark { mint } else { oklch(0.5, 0.1, 175.) },
        brand: if dark { mint } else { ink },
        on_brand: if dark { ink } else { cream },
        good: oklch(0.7, 0.14, 160.),
        warn: oklch(0.76, 0.14, 70.),
        danger: oklch(if dark { 0.7 } else { 0.56 }, 0.17, 25.),
        side: if dark {
            oklch(0.175, 0.024, INK_HUE)
        } else {
            oklch(0.965, 0.012, 190.)
        },
        faint: if dark {
            oklcha(1., 0., 0., 0.04)
        } else {
            oklcha(0.3, 0.04, INK_HUE, 0.04)
        },
        solid: false,
        forced: false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    /// WCAG relative luminance of a colour laid over `under`. Rune's colours are linear sRGB,
    /// but translucent fills blend in display (gamma-encoded) values, as the screen shows them.
    fn luminance(c: rune::Color, under: rune::Color) -> f32 {
        let encode = |x: f32| {
            let x = x.clamp(0., 1.);
            if x <= 0.0031308 {
                x * 12.92
            } else {
                1.055 * x.powf(1. / 2.4) - 0.055
            }
        };
        let decode = |x: f32| {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        let mix = |x: f32, y: f32| decode(encode(x) * c.a + encode(y) * (1. - c.a));
        0.2126 * mix(c.r, under.r) + 0.7152 * mix(c.g, under.g) + 0.0722 * mix(c.b, under.b)
    }
    pub(crate) fn contrast(fg: rune::Color, bg: rune::Color, under: rune::Color) -> f32 {
        let (a, b) = (luminance(fg, under), luminance(bg, under));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn colours_meet_wcag_contrast() {
        let mut failed = vec![];
        for dark in [false, true] {
            let p = super::paint(if dark { "Dark" } else { "Light" }, false);
            let t = p.t;
            let surfaces = [("bg", t.bg), ("card", t.card), ("sidebar", p.side)];
            // Body text, secondary text and accent-coloured text (links, notes from Orbit)
            // need 4.5:1 on every surface; focus rings and icons, 3:1.
            for (name, bg) in surfaces {
                for (what, fg, need) in [
                    ("text", t.text, 4.5),
                    ("secondary", t.text_secondary, 4.5),
                    ("accent text", p.accent_text, 4.5),
                    ("accent ring or icon", p.accent, 3.),
                    ("danger text", p.danger, 4.5),
                ] {
                    let r = contrast(fg, bg, bg);
                    if r < need {
                        failed.push(format!("{what} on {name} ({dark}): {r:.2}"))
                    }
                }
            }
            let r = contrast(p.on_brand, p.brand, p.brand);
            if r < 4.5 {
                failed.push(format!("on_brand on brand ({dark}): {r:.2}"))
            }
            // Secondary text on a control's track, as in the search box's placeholder.
            let track = luminance(t.control_track, t.card);
            let r = (luminance(t.text_secondary, t.card).max(track) + 0.05)
                / (luminance(t.text_secondary, t.card).min(track) + 0.05);
            if r < 4.5 {
                failed.push(format!("secondary on track ({dark}): {r:.2}"))
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
