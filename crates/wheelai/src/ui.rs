//! Shared look for every WheelAI surface: Orbit's palette, one type scale, line icons, motion
//! and a small set of controls.
use crate::mascot::{cream, ink, mint};
use rune::{
    Align, Color, El, Icon, IntoPressHandler, LiveText, LoopSpec, Spring, SpringPair, TextEdit,
    Transition, Tx, col, el, icon, oklch, oklcha, row, text, text_input,
    tok::{self, TextStyle, Theme, motion},
};

pub const TITLE: TextStyle = TextStyle::new(20., 600.).tracking(-0.3);
pub const BODY: TextStyle = TextStyle::new(13., 400.);
pub const MEDIUM: TextStyle = TextStyle::new(13., 500.);
/// The app's name beside Orbit.
pub const HEADLINE: TextStyle = TextStyle::new(17., 600.);
/// The sidebar's tabs.
pub const NAV: TextStyle = TextStyle::new(14.5, 400.);
pub const NAV_ON: TextStyle = TextStyle::new(14.5, 500.);
pub const SMALL: TextStyle = TextStyle::new(12., 400.);
pub const LABEL: TextStyle = TextStyle::new(12., 500.);
pub const KEY: TextStyle = TextStyle::new(11., 500.);

/// A gentle spring with a trace of overshoot, for things that arrive.
pub const ARRIVE: Spring = Spring::new(0.34, 0.08);
/// A smooth glide with no overshoot, for whole sections that move into place.
pub const GLIDE: Spring = Spring::new(0.46, 0.);
/// A quick settle without overshoot, for things that leave.
pub const LEAVE: Spring = Spring::new(0.16, 0.);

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
mod contrast;
pub use crate::icons::*;
pub use contrast::for_system;

/// Saved actions' icons, by action id: the names `wheelai_core::ICONS` allows.
pub type Own = Vec<(String, String)>;
pub fn own_icons(p: &wheelai_core::Preferences) -> Own {
    p.saved
        .iter()
        .map(|a| (a.id.clone(), a.icon.clone()))
        .collect()
}
/// The icons a saved action can have, in the order the picker shows them.
pub const OWN_ICONS: [(&str, &Icon); 14] = [
    ("sparkle", &SPARK),
    ("magic-wand", &WAND),
    ("heart", &HEART),
    ("star", &STAR),
    ("lightning", &BOLT),
    ("rocket-launch", &ROCKET),
    ("coffee", &COFFEE),
    ("code", &CODE),
    ("envelope-simple", &MAIL),
    ("book-open", &BOOK),
    ("graduation-cap", &CAP),
    ("music-notes", &MUSIC),
    ("leaf", &LEAF),
    ("hand-waving", &WAVE),
];
/// A saved action's icon by name; the spark when it has none.
pub fn own_icon(name: &str) -> &'static Icon {
    OWN_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&SPARK, |(_, i)| i)
}
/// The glyph for an action id: a built-in's own, or the one picked for a saved action.
pub fn action_icon(id: &str, own: &Own) -> &'static Icon {
    if let Some((_, name)) = own.iter().find(|(i, _)| i == id) {
        return own_icon(name);
    }
    match id {
        "wheel" => &WHEEL,
        "pause" => &PAUSE,
        "rephrase" => &REPHRASE,
        "shorten" => &SHORTEN,
        "grammar" => &CHECK,
        "professional" => &BRIEFCASE,
        "friendly" => &SMILE,
        "expand" => &EXPAND,
        "translate" => &GLOBE,
        _ => &SPARK,
    }
}

/// Fades and lifts in, as a page or a toast arrives.
pub fn rise() -> Transition {
    Transition::offset(0., 6.)
        .combined(Transition::opacity())
        .springs(motion::pair::GLIDE)
}
/// How a page's sections arrive: from below when moving down the sidebar, from above when
/// moving up, and leaving with a quick fade so the old page never crowds the new one.
pub fn arrive(forward: bool) -> Transition {
    let dy = if forward { 14. } else { -14. };
    Transition::asymmetric(
        Transition::offset(0., dy).combined(Transition::opacity()),
        Transition::opacity(),
    )
    .springs(SpringPair::new(GLIDE, LEAVE))
}
/// When a page's `i`th section arrives, after its title: close enough to read as one motion.
pub fn cascade(i: usize) -> f32 {
    0.045 * (i as f32 + 1.).min(6.)
}
/// A page's sections, in order; the window shows them one after another.
#[derive(Default)]
pub struct Page(pub Vec<El>);
impl Page {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn child(mut self, section: El) -> Self {
        self.0.push(section);
        self
    }
    pub fn children(mut self, sections: impl IntoIterator<Item = El>) -> Self {
        self.0.extend(sections);
        self
    }
}
/// Grows in from the centre and leaves quickly.
pub fn pop() -> Transition {
    Transition::scale(0.94)
        .combined(Transition::opacity())
        .springs(SpringPair::new(ARRIVE, LEAVE))
}

pub fn label(p: Paint, s: impl Into<String>) -> El {
    text(s.into()).font(BODY).color(p.t.text)
}
pub fn note(p: Paint, s: impl Into<String>) -> El {
    text(s.into()).font(SMALL).color(p.t.text_secondary).wrap()
}
pub fn heading(p: Paint, s: &str) -> El {
    text(s.to_string())
        .font(LABEL)
        .color(p.t.text_secondary)
        .ml(2.)
}
pub fn line() -> El {
    row().gap(8.).center_y()
}
pub fn glyph(p: Paint, i: &'static Icon, size: f32) -> El {
    icon(i, size).color(p.t.text_secondary)
}

fn base<M>(name: &str, f: impl IntoPressHandler<M>) -> El {
    row()
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .center()
        .gap(6.)
        .h(28.)
        .px(12.)
        .radius(7.)
        .press_scale(0.97)
        .on_press(f)
}
/// A quiet button.
pub fn button<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    quiet(p, &name, f).child(text(name).font(LABEL).color(p.t.text).a11y_hidden())
}
/// A `button` whose words change while it shows, such as a countdown, without rebuilding the
/// view. Screen readers hear `name`.
pub fn live_button<M>(p: Paint, name: &str, words: &LiveText, f: impl IntoPressHandler<M>) -> El {
    quiet(p, name, f).child(
        text(words.get().to_string())
            .font(LABEL)
            .color(p.t.text)
            .live_text_reflow(words)
            .a11y_hidden(),
    )
}
fn quiet<M>(p: Paint, name: &str, f: impl IntoPressHandler<M>) -> El {
    base(name, f)
        .fill(p.t.control_track)
        .hover_fill(p.t.control_off)
        .focus_border(p.accent)
        .border(1., p.edge())
}
/// A square icon button in the quiet style, with a tooltip. As tall as a text button, so it's easy to hit.
pub fn quiet_tool<M>(p: Paint, i: &'static Icon, name: &str, f: impl IntoPressHandler<M>) -> El {
    quiet(p, name, f)
        .size(28., 28.)
        .px(0.)
        .radius(6.)
        .help(name.to_string())
        .child(icon(i, 13.).color(p.t.text).a11y_hidden())
}
/// The one emphasised action on a surface, in Orbit's ink (mint in dark).
pub fn primary<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    base(&name, f)
        .fill(p.brand)
        .hover_fill(p.brand.alpha(0.86))
        .focus_border(p.accent)
        .border(1., Color::TRANSPARENT)
        .child(text(name).font(LABEL).color(p.on_brand).a11y_hidden())
}
/// A destructive action.
pub fn danger<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    base(&name, f)
        .hover_fill(p.danger.alpha(0.1))
        .child(text(name).font(LABEL).color(p.danger).a11y_hidden())
}
/// A square icon button with a tooltip, as tall as a text button.
pub fn tool<M>(p: Paint, i: &'static Icon, name: &str, f: impl IntoPressHandler<M>) -> El {
    base(name, f)
        .size(28., 28.)
        .px(0.)
        .radius(6.)
        .hover_fill(p.t.control_track)
        .help(name.to_string())
        .child(glyph(p, i, 15.))
}
/// An on/off switch with a springing knob.
pub fn switch<M>(p: Paint, name: &str, on: bool, f: impl IntoPressHandler<M>) -> El {
    let (w, h, k) = (32., 19., 15.);
    let inset = (h - k) / 2.;
    let (track, knob, edge) = p.switch(on);
    let s = el()
        .role("switch")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .focus_border(p.accent)
        .size(w, h)
        .radius(h / 2.)
        .fill(track)
        .motion(motion::SNAP)
        .on_press(f)
        .child(
            el().key("knob")
                .size(k, k)
                .absolute(if on { w - k - inset } else { inset }, inset)
                .radius(k / 2.)
                .fill(knob)
                .shadow(1., 2., p.t.knob_shadow),
        );
    match edge {
        Some(c) => s.border(1., c),
        None => s,
    }
}
/// Mutually exclusive options with a sliding indicator.
pub fn segmented<S: 'static>(
    p: Paint,
    key: &str,
    options: &[&'static str],
    current: usize,
    f: fn(&mut S, &'static str),
) -> El {
    let (seg, h, pad) = (68., 26., 2.);
    let (chosen, on_chosen) = p.chosen();
    let mut segs = row();
    for (i, name) in options.iter().copied().enumerate() {
        segs = segs.child(
            el().key(name)
                .role("radio")
                .label(name)
                .checked(i == current)
                .focusable(true)
                .size(seg, h - 2. * pad)
                .center()
                .on_press(move |s: &mut S| f(s, name))
                .child(
                    text(name)
                        .font(LABEL)
                        .color(if i == current {
                            on_chosen
                        } else {
                            p.t.text_secondary
                        })
                        .a11y_hidden(),
                ),
        );
    }
    el().key(key)
        .role("radiogroup")
        .size(seg * options.len() as f32 + 2. * pad, h)
        .padding(pad)
        .radius(7.)
        .fill(p.t.control_track)
        .border(p.rim(), p.edge())
        .motion(motion::SNAP)
        .child(
            el().key("indicator")
                .size(seg, h - 2. * pad)
                .absolute(pad + current as f32 * seg, pad)
                .radius(5.)
                .fill(chosen)
                .shadow(1., 2., p.t.shadow_soft)
                .motion(ARRIVE),
        )
        .child(segs)
}
/// A value with − and + either side.
pub fn stepper<M1, M2>(
    p: Paint,
    value: String,
    less: impl IntoPressHandler<M1>,
    more: impl IntoPressHandler<M2>,
) -> El {
    row()
        .h(26.)
        .radius(7.)
        .fill(p.t.control_track)
        .border(p.rim(), p.edge())
        .center_y()
        .child(tool(p, &MINUS, "Decrease", less))
        .child(
            text(value)
                .font(LABEL)
                .color(p.t.text)
                .min_w(52.)
                .align(Align::Center),
        )
        .child(tool(p, &PLUS, "Increase", more))
}
/// A coloured dot and a short state.
pub fn status(p: Paint, s: impl Into<String>, c: Color) -> El {
    let s = s.into();
    // Keyed by its words, so a change crossfades instead of the text swapping in place.
    row()
        .key(format!("status-{s}"))
        .transition(pop())
        .gap(7.)
        .center_y()
        .child(el().size(6., 6.).radius(3.).fill(c))
        .child(text(s).font(SMALL).color(p.t.text_secondary).truncate())
}
/// One key of a shortcut, as printed on the keyboard.
pub fn keycap(p: Paint, s: &str) -> El {
    row()
        .h(20.)
        .min_w(20.)
        .px(5.)
        .radius(5.)
        .center()
        .fill(p.t.control_track)
        .border(1., p.t.card_border)
        .child(text(s.to_string()).font(KEY).color(p.t.text_secondary))
}
pub fn keycaps(p: Paint, caps: &[String]) -> El {
    let mut r = row().gap(3.).center_y();
    for c in caps {
        r = r.child(keycap(p, c))
    }
    r
}
/// An arc turning on the shared clock.
pub fn spinner(p: Paint, size: f32) -> El {
    icon(&ARC, size)
        .color(p.accent)
        .looping(LoopSpec::rotation(0.75))
}
pub fn field(
    p: Paint,
    key: &'static str,
    value: &TextEdit,
    placeholder: &str,
    edit: fn(&mut crate::State) -> &mut TextEdit,
) -> El {
    one_line(p, text_input(value, BODY))
        .key(key)
        .label(placeholder.to_string())
        .placeholder(placeholder.to_string(), p.t.text_secondary)
        .on_edit(edit)
}
/// The look of a one-line text box.
pub fn one_line(p: Paint, input: El) -> El {
    well(p, input).h(30.).px(10.).py(6.).radius(7.)
}
fn well(p: Paint, input: El) -> El {
    input
        .color(p.t.text)
        .fill(p.t.control_track)
        .border(1., p.edge())
        .focus_border(p.accent)
}
/// A text box for an instruction, a few lines high. Return adds a line; ⌘Return or Ctrl+Enter
/// runs `save`, and Return still confirms an IME word.
pub fn instruction(
    p: Paint,
    key: &'static str,
    value: &TextEdit,
    label: String,
    edit: fn(&mut crate::State) -> &mut TextEdit,
    save: fn(&mut crate::State),
) -> El {
    well(p, text_input(value, BODY.lh(20.)))
        .key(key)
        .label(label)
        .padding(10.)
        .radius(8.)
        .return_inserts_newline(true)
        .on_submit(move |s: &mut crate::State, _: &mut Tx| save(s))
        .on_edit(edit)
}
/// Words that do something when pressed, drawn as a link. `name` says what, for screen readers.
pub fn link(
    p: Paint,
    words: &'static str,
    name: String,
    press: impl Fn(&mut crate::State, &mut Tx) + 'static,
) -> El {
    text(words)
        .font(LABEL)
        .color(p.accent_text)
        .role("link")
        .label(name)
        .focusable(true)
        .press_scale(0.97)
        .on_press(press)
}
/// A link to a web page.
pub fn web_link(p: Paint, words: &'static str, name: String, url: &'static str) -> El {
    link(p, words, name, move |_, tx| {
        let _ = tx.open_url(url);
    })
}
/// A dialog's surface with its title on top, for `scrim`. Escape runs `close`.
pub fn sheet(
    p: Paint,
    key: &'static str,
    title: &'static str,
    width: f32,
    close: fn(&mut crate::State),
) -> El {
    col()
        .key(key)
        .modal(true, close)
        .w(width)
        .padding(20.)
        .radius(14.)
        .fill(p.t.bg)
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
        .transition(pop())
        .child(text(title).font(HEADLINE).color(p.t.text))
}
/// A dialog, centred over the window with everything behind it dimmed.
pub fn scrim(p: Paint, sheet: El) -> El {
    el().key("scrim")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .fill(Color::BLACK.alpha(if p.dark { 0.45 } else { 0.25 }))
        .center()
        .child(sheet)
}
/// Why what a dialog was asked for didn't happen.
pub fn problem(p: Paint, words: &'static str) -> El {
    text(words)
        .font(SMALL)
        .color(p.danger)
        .role("alert")
        .label(words)
}
/// A dialog's buttons, at its right edge.
pub fn answers(cancel: El, yes: El) -> El {
    row()
        .gap(8.)
        .center_y()
        .child(el().grow(1.))
        .child(cancel)
        .child(yes)
}
/// A search box: the magnifier inside one rounded field that rings when focused, and a clear
/// button once something is typed.
pub fn search(
    p: Paint,
    key: &'static str,
    value: &TextEdit,
    placeholder: &str,
    edit: fn(&mut crate::State) -> &mut TextEdit,
) -> El {
    let mut b = row()
        .key(format!("{key}-box"))
        .h(36.)
        .pl(12.)
        .pr(5.)
        .gap(8.)
        .radius(10.)
        .center_y()
        .fill(p.t.control_track)
        .border(p.rim(), p.edge())
        .focus_within_ring(1.5, 0., p.accent)
        .child(icon(&SEARCH, 16.).color(p.t.text_secondary).a11y_hidden())
        .child(
            text_input(value, BODY)
                .key(key)
                .label(placeholder.to_string())
                .placeholder(placeholder.to_string(), p.t.text_secondary)
                .color(p.t.text)
                .grow(1.)
                .py(8.)
                .on_edit(edit),
        );
    if !value.text.is_empty() {
        b = b.child(
            base("Clear search", move |s: &mut crate::State| {
                *edit(s) = TextEdit::new("")
            })
            .key(format!("{key}-clear"))
            .size(26., 26.)
            .px(0.)
            .radius(13.)
            .help("Clear search")
            .transition(pop())
            .child(icon(&CLEAR, 16.).color(p.t.text_secondary)),
        )
    }
    b
}
/// Rows on one plain surface, separated by hairlines, with an optional heading above.
pub fn group(p: Paint, key: &str, title: &str, rows: impl IntoIterator<Item = El>) -> El {
    let mut card = col()
        .key("rows")
        .radius(10.)
        .fill(p.t.card)
        .border(1., p.t.card_border);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(
                el().key(format!("sep{i}"))
                    .h(1.)
                    .mx(14.)
                    .fill(p.t.separator)
                    .a11y_hidden(),
            )
        }
        card = card.child(r)
    }
    let mut c = col().key(key).gap(8.);
    if !title.is_empty() {
        c = c.child(heading(p, title))
    }
    c.child(card)
}
/// A row like [`item`], led by an icon on a soft accent chip.
pub fn icon_item(
    p: Paint,
    i: &'static Icon,
    title: impl Into<String>,
    detail: &str,
    control: El,
) -> El {
    lead_item(p, chip(p, i), title, detail, control)
}
/// An icon on a soft accent chip.
pub fn chip(p: Paint, i: &'static Icon) -> El {
    el().size(28., 28.)
        .radius(14.)
        .center()
        .fill(p.accent.alpha(if p.dark { 0.16 } else { 0.1 }))
        .a11y_hidden()
        .child(icon(i, 15.).color(p.accent))
}
/// A row like [`item`], led by `lead`: an icon or a picture, hidden from screen readers.
pub fn lead_item(p: Paint, lead: El, title: impl Into<String>, detail: &str, control: El) -> El {
    let mut words = col().gap(2.).grow(1.).shrink().child(label(p, title));
    if !detail.is_empty() {
        words = words.child(note(p, detail))
    }
    row()
        .min_h(48.)
        .px(14.)
        .py(8.)
        .gap(12.)
        .center_y()
        .child(lead)
        .child(words)
        .child(control)
}
/// A row: a title, an optional explanation and a trailing control.
pub fn item(p: Paint, title: impl Into<String>, detail: &str, control: El) -> El {
    let mut words = col().gap(2.).grow(1.).shrink().child(label(p, title));
    if !detail.is_empty() {
        words = words.child(note(p, detail))
    }
    row()
        .min_h(44.)
        .px(14.)
        .py(8.)
        .gap(12.)
        .center_y()
        .child(words)
        .child(control)
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn every_allowed_icon_is_drawn() {
        let names: Vec<_> = super::OWN_ICONS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, wheelai_core::ICONS);
    }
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
