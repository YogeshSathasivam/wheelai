//! WheelAI's colours under a Windows contrast theme, and how its controls stay plain to see there:
//! those themes draw buttons, fields and pages on one ground, so nothing may rest on a soft fill.
use super::Paint;
use rune::{Color, El};

/// On Windows, the system's colours in place of WheelAI's while a contrast theme is on, and an
/// opaque overlay while transparency effects are off. Orbit keeps its own colours: it's an
/// illustration. macOS draws its own accessibility looks, so nothing changes there.
pub fn for_system<S>(mut p: Paint, cx: &rune::Cx<S>) -> Paint {
    if !cfg!(windows) {
        return p;
    }
    p.solid = cx.system_reduced_transparency();
    match cx.system_contrast() {
        Some(c) => contrast_theme(p, c),
        None => p,
    }
}
/// WheelAI's colours under a contrast theme: only the theme's own, each on the ground it's
/// meant for. Warnings and errors keep their words and lose their colour.
fn contrast_theme(mut p: Paint, c: rune::SystemContrast) -> Paint {
    p.solid = true;
    p.forced = true;
    p.t.bg = c.window;
    p.t.card = c.window;
    p.side = c.window;
    p.faint = c.window;
    p.t.text = c.text;
    p.t.text_secondary = c.text;
    p.t.card_border = c.text;
    p.t.separator = c.disabled;
    p.t.control_track = c.button;
    p.t.control_off = c.highlight.alpha(0.25);
    p.t.indicator = c.highlight;
    p.t.knob = c.highlight_text;
    p.t.hover = c.highlight.alpha(0.25);
    p.t.press = c.highlight.alpha(0.4);
    p.accent = c.highlight;
    p.accent_text = c.link;
    p.brand = c.highlight;
    p.on_brand = c.highlight_text;
    p.good = c.highlight;
    p.warn = c.text;
    p.danger = c.text;
    p
}

impl Paint {
    /// The edge of a button or field: its fill alone shows where it is, except under a contrast
    /// theme.
    pub fn edge(self) -> Color {
        if self.forced {
            self.t.text
        } else {
            Color::TRANSPARENT
        }
    }
    /// A switch's track, knob and, under a contrast theme, edge.
    pub fn switch(self, on: bool) -> (Color, Color, Option<Color>) {
        match (self.forced, on) {
            (false, true) => (self.accent, Color::WHITE, None),
            (false, false) => (self.t.control_off, Color::WHITE, None),
            (true, true) => (self.brand, self.on_brand, Some(self.t.text)),
            (true, false) => (self.t.bg, self.t.text, Some(self.t.text)),
        }
    }
    /// The fill and text of the chosen one of a few options.
    pub fn chosen(self) -> (Color, Color) {
        if self.forced {
            (self.brand, self.on_brand)
        } else if self.dark {
            (self.t.control_off, self.t.text)
        } else {
            (self.t.card, self.t.text)
        }
    }
    /// How wide `edge` is on a control that has none otherwise. Borders are painted inside a
    /// control and take no room, so nothing moves.
    pub fn rim(self) -> f32 {
        if self.forced { 1. } else { 0. }
    }
    /// A row of a list the arrow keys move through, marked when they're on it: a soft fill, or a
    /// ring under a contrast theme.
    pub fn at_row(self, row: El, here: bool) -> El {
        match (self.forced, here) {
            (true, true) => row.border(2., self.accent),
            (false, true) => row.fill(self.t.control_track),
            (_, false) => row,
        }
    }
    /// The edge of an empty checkbox or a mark drawn as an outline.
    pub fn box_edge(self) -> Color {
        if self.forced {
            self.t.text
        } else {
            self.t.control_off
        }
    }
    /// What an empty square or an unused mark is filled with.
    pub fn unused(self) -> Color {
        if self.forced {
            self.t.control_off
        } else {
            self.t.control_track
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::{paint, tests::contrast};
    /// Windows 11's four contrast themes, from `C:\Windows\Resources\Ease of Access Themes`:
    /// window, text, highlight, highlight text, disabled, button, button text, link.
    const CONTRAST_THEMES: [&str; 4] = [
        "Aquatic: 202020 FFFFFF 8EE3F0 263B50 A6A6A6 202020 FFFFFF 75E9FC",
        "Desert: FFFAEF 3D3D3D 903909 FFF5E3 676767 FFFAEF 202020 1C5E75",
        "Dusk: 2D3236 FFFFFF A1BFDE 212D3B A6A6A6 2D3236 B6F6F0 70EBDE",
        "Night sky: 000000 FFFFFF D6B4FD 2B2B2B A6A6A6 000000 FFEE32 8080FF",
    ];
    /// Under a contrast theme every pairing WheelAI draws, solid glass included, is the theme's
    /// own, whatever WheelAI's appearance setting is.
    #[test]
    fn contrast_themes_keep_wcag_contrast() {
        let mut failed = vec![];
        for row in CONTRAST_THEMES {
            let (theme, hex) = row.split_once(": ").unwrap();
            let hex: Vec<_> = hex.split(' ').collect();
            let c = |i: usize| rune::Color::srgb(u32::from_str_radix(hex[i], 16).unwrap());
            let c = rune::SystemContrast {
                window: c(0),
                text: c(1),
                highlight: c(2),
                highlight_text: c(3),
                disabled: c(4),
                button: c(5),
                button_text: c(6),
                link: c(7),
            };
            for appearance in ["Light", "Dark"] {
                let p = super::contrast_theme(paint(appearance, false), c);
                assert!(p.solid && p.forced);
                let t = p.t;
                for (name, bg) in [("bg", t.bg), ("card", t.card), ("sidebar", p.side)] {
                    for (what, fg, need) in [
                        ("text", t.text, 4.5),
                        ("secondary", t.text_secondary, 4.5),
                        ("accent text", p.accent_text, 4.5),
                        ("danger text", p.danger, 4.5),
                        ("accent ring or icon", p.accent, 3.),
                        ("status dot", p.good, 3.),
                        ("warning dot", p.warn, 3.),
                    ] {
                        let r = contrast(fg, bg, bg);
                        if r < need {
                            failed.push(format!("{what} on {name} ({theme}, {appearance}): {r:.2}"))
                        }
                    }
                }
                // A button's words stay readable while the pointer is over it.
                let r = contrast(t.text, t.control_off, t.control_track);
                if r < 4.5 {
                    failed.push(format!("text on hover ({theme}, {appearance}): {r:.2}"))
                }
                for (what, fg, bg) in [
                    ("on_brand on brand", p.on_brand, p.brand),
                    ("knob on indicator", t.knob, t.indicator),
                    ("secondary on track", t.text_secondary, t.control_track),
                    ("chosen option", p.chosen().1, p.chosen().0),
                    ("chosen option on its track", p.chosen().0, t.control_track),
                    ("switch knob, on", p.switch(true).1, p.switch(true).0),
                    ("switch knob, off", p.switch(false).1, p.switch(false).0),
                    ("switch edge", p.switch(false).2.unwrap(), t.card),
                    ("button edge", p.edge(), t.card),
                    ("checkbox edge", p.box_edge(), t.card),
                    ("list ring", p.accent, t.card),
                ] {
                    let r = contrast(fg, bg, bg);
                    if r < 4.5 {
                        failed.push(format!("{what} ({theme}, {appearance}): {r:.2}"))
                    }
                }
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
