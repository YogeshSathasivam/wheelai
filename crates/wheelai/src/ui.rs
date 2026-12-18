//! Shared look for every WheelAI surface: Orbit's palette, one type scale, line icons, motion
//! and a small set of controls.
use rune::{
    Align, Color, El, Icon, IntoPressHandler, LiveText, LoopSpec, Spring, SpringPair, TextEdit,
    Transition, col, el, icon, oklch, oklcha, row, text, text_input,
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
    /// The one emphasised button and the chosen wheel position: ink in light, mint in dark.
    pub brand: Color,
    /// Text and icons on `brand`.
    pub on_brand: Color,
    pub good: Color,
    pub warn: Color,
    pub danger: Color,
    pub side: Color,
    pub faint: Color,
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
    let ink = oklch(0.29, 0.042, INK_HUE);
    let mint = oklch(0.85, 0.1, 177.);
    let cream = oklch(0.97, 0.03, 84.);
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
    }
}

macro_rules! icons {
    ($($id:ident $name:literal $body:literal;)*) => {$(
        pub static $id: Icon = Icon {
            name: $name,
            view: 24.,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    )*};
}
icons! {
    WHEEL "wheel" r#"<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="2.5"/><path d="M12 3.5v6M12 14.5v6M3.5 12h6M14.5 12h6"/>"#;
    HOME "home" r#"<path d="M4 10.5L12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1z"/>"#;
    GRID "grid" r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v17M3.5 12h17"/>"#;
    GEAR "gear" r#"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"#;
    INFO "info" r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8v.01"/>"#;
    KEYBOARD "keyboard" r#"<rect x="3" y="6.5" width="18" height="11" rx="2"/><path d="M7 10.5h.01M10.5 10.5h.01M14 10.5h.01M17 10.5h.01M8.5 14h7"/>"#;
    PAUSE "pause" r#"<path d="M9 7v10M15 7v10"/>"#;
    CHECK "check" r#"<path d="M5.5 12.5l4 4 9-9"/>"#;
    CLOSE "close" r#"<path d="M7 7l10 10M17 7L7 17"/>"#;
    PLUS "plus" r#"<path d="M12 6v12M6 12h12"/>"#;
    MINUS "minus" r#"<path d="M6 12h12"/>"#;
    UNDO "undo" r#"<path d="M9 14l-4.5-4.5L9 5"/><path d="M4.5 9.5H14a5 5 0 0 1 0 10h-3"/>"#;
    ARC "arc" r#"<path d="M12 3.5a8.5 8.5 0 0 1 8.5 8.5"/>"#;
    SEARCH "search" r#"<circle cx="11" cy="11" r="6"/><path d="M15.5 15.5L20 20"/>"#;
    UP "up" r#"<path d="M12 18V6M7 11l5-5 5 5"/>"#;
    TRASH "trash" r#"<path d="M5 7h14M10 7V5h4v2M7 7l.8 12h8.4L17 7"/>"#;
    PEN "pen" r#"<path d="M5 19h3.5L18.5 9 15 5.5l-10 10z"/>"#;
    REPHRASE "rephrase" r#"<path d="M19.5 11A7.5 7.5 0 0 0 6 6.6L4.5 8M4.5 4.5V8H8M4.5 13A7.5 7.5 0 0 0 18 17.4l1.5-1.4M19.5 19.5V16H16"/>"#;
    SHORTEN "shorten" r#"<path d="M5 7.5h14M5 12h9M5 16.5h5"/>"#;
    BRIEFCASE "briefcase" r#"<rect x="4" y="7.5" width="16" height="11.5" rx="2"/><path d="M9 7.5V6a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 6v1.5"/>"#;
    SMILE "smile" r#"<circle cx="12" cy="12" r="8.5"/><path d="M8.8 14.2a4 4 0 0 0 6.4 0M9.2 9.8v.01M14.8 9.8v.01"/>"#;
    EXPAND "expand" r#"<path d="M5 6.5h14M5 10.5h14M5 14.5h14M5 18.5h9"/>"#;
    GLOBE "globe" r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.3 2.4 3.4 5.2 3.4 8.5s-1.1 6.1-3.4 8.5c-2.3-2.4-3.4-5.2-3.4-8.5s1.1-6.1 3.4-8.5z"/>"#;
    LINES "lines" r#"<path d="M5 7h14M5 11h14M5 15h8"/>"#;
    BULLETS "bullets" r#"<path d="M10 7h9M10 12h9M10 17h9M5.5 7h.01M5.5 12h.01M5.5 17h.01"/>"#;
    BULB "bulb" r#"<path d="M9.5 18h5M10.5 21h3M12 3.5a5.5 5.5 0 0 0-3.2 10V16h6.4v-2.5A5.5 5.5 0 0 0 12 3.5z"/>"#;
    PROMPT "prompt" r#"<path d="M6 8l4 4-4 4M12.5 16H18"/>"#;
    ARROW "arrow" r#"<path d="M7.5 16.5l9-9M9 7.5h7.5V15"/>"#;
    CLOCK "clock" r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>"#;
    CHEVRON "chevron" r#"<path d="M7 10l5 5 5-5"/>"#;
    BOT "bot" r#"<rect x="4.5" y="7" width="15" height="11" rx="4"/><path d="M9.5 12v1.5M14.5 12v1.5M12 7V4.5"/>"#;
    SPARK "spark" r#"<path d="M12 4.5l1.7 4.8 4.8 1.7-4.8 1.7L12 17.5l-1.7-4.8L5.5 11l4.8-1.7z"/>"#;
}

/// The glyph for an action id; saved actions share the spark.
pub fn action_icon(id: &str) -> &'static Icon {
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
        "custom" => &PEN,
        "summary" => &LINES,
        "bullets" => &BULLETS,
        "simple" => &BULB,
        "prompt" => &PROMPT,
        "assertive" => &ARROW,
        _ => &SPARK,
    }
}

/// Fades and lifts in, as a page or a toast arrives.
pub fn rise() -> Transition {
    Transition::offset(0., 6.)
        .combined(Transition::opacity())
        .springs(motion::pair::GLIDE)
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
        .border(1., Color::TRANSPARENT)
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
/// A square icon button with a tooltip.
pub fn tool<M>(p: Paint, i: &'static Icon, name: &str, f: impl IntoPressHandler<M>) -> El {
    base(name, f)
        .size(26., 26.)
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
    el().role("switch")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .focus_border(p.accent)
        .size(w, h)
        .radius(h / 2.)
        .fill(if on { p.accent } else { p.t.control_off })
        .motion(motion::SNAP)
        .on_press(f)
        .child(
            el().key("knob")
                .size(k, k)
                .absolute(if on { w - k - inset } else { inset }, inset)
                .radius(k / 2.)
                .fill(Color::WHITE)
                .shadow(1., 2., p.t.knob_shadow),
        )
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
                            p.t.text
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
        .motion(motion::SNAP)
        .child(
            el().key("indicator")
                .size(seg, h - 2. * pad)
                .absolute(pad + current as f32 * seg, pad)
                .radius(5.)
                .fill(if p.dark { p.t.control_off } else { p.t.card })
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
    row()
        .gap(7.)
        .center_y()
        .child(el().size(6., 6.).radius(3.).fill(c))
        .child(
            text(s.into())
                .font(SMALL)
                .color(p.t.text_secondary)
                .truncate(),
        )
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
    text_input(value, BODY)
        .key(key)
        .label(placeholder.to_string())
        .placeholder(placeholder.to_string(), p.t.text_secondary)
        .color(p.t.text)
        .h(30.)
        .px(10.)
        .py(6.)
        .radius(7.)
        .fill(p.t.control_track)
        .border(1., Color::TRANSPARENT)
        .focus_border(p.accent)
        .on_edit(edit)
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
