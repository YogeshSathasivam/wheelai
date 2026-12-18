//! Shared look for every WheelAI surface: palette, type, icons, motion and controls.
use rune::{
    Color, El, Icon, IntoPressHandler, LoopSpec, TextEdit, Transition, col, el, icon, oklch,
    oklcha, row, text, text_input,
    tok::{self, TextStyle, Theme, motion, type_},
};

pub const HEADING: TextStyle = TextStyle::new(18., 650.).tracking(-0.15);
pub const STRONG: TextStyle = TextStyle::new(13., 600.);
pub const CAPTION: TextStyle = TextStyle::new(11.5, 450.);
pub const KEY: TextStyle = TextStyle::new(11.5, 600.);

#[derive(Clone, Copy)]
pub struct Paint {
    pub t: Theme,
    pub dark: bool,
    pub accent: Color,
    pub accent2: Color,
    pub soft: Color,
    pub good: Color,
    pub warn: Color,
    pub danger: Color,
    pub side: Color,
}
pub fn paint(appearance: &str, system_dark: bool) -> Paint {
    let dark = match appearance {
        "Dark" => true,
        "Light" => false,
        _ => system_dark,
    };
    let mut t = tok::theme(dark);
    let l = if dark { 0.68 } else { 0.58 };
    if dark {
        t.bg = oklch(0.17, 0.008, 275.);
        t.card = oklch(0.215, 0.01, 275.);
    }
    Paint {
        t,
        dark,
        accent: oklch(l, 0.17, 278.),
        accent2: oklch(l + 0.04, 0.17, 328.),
        soft: oklcha(l, 0.17, 278., if dark { 0.2 } else { 0.12 }),
        good: oklch(l + 0.04, 0.15, 152.),
        warn: oklch(l + 0.1, 0.15, 70.),
        danger: oklch(l, 0.19, 22.),
        side: if dark {
            oklch(0.15, 0.008, 275.)
        } else {
            oklch(0.935, 0.006, 275.)
        },
    }
}

macro_rules! icons {
    ($($id:ident $name:literal $body:literal;)*) => {$(
        pub static $id: Icon = Icon {
            name: $name,
            view: 24.,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    )*};
}
icons! {
    WHEEL "wheel" r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/><path d="M12 3v6M12 15v6M3 12h6M15 12h6"/>"#;
    SPARK "spark" r#"<path d="M12 3.5l1.9 5.1 5.1 1.9-5.1 1.9L12 17.5l-1.9-5.1L5 10.5l5.1-1.9z"/><path d="M18.5 16.5v4M16.5 18.5h4"/>"#;
    SLIDERS "sliders" r#"<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>"#;
    GRID "grid" r#"<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>"#;
    SHIELD "shield" r#"<path d="M12 3l7 2.6V11c0 4.4-3 8-7 10-4-2-7-5.6-7-10V5.6z"/><path d="M9 12l2 2 4-4"/>"#;
    PLUG "plug" r#"<path d="M9 3v4M15 3v4M6.5 7h11v4a5.5 5.5 0 0 1-11 0zM12 16.5V21"/>"#;
    INFO "info" r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.5v.01"/>"#;
    KEYBOARD "keyboard" r#"<rect x="3" y="6" width="18" height="12" rx="2.5"/><path d="M7 10h.01M10.5 10h.01M14 10h.01M17 10h.01M8 14h8"/>"#;
    PAUSE "pause" r#"<path d="M9 6v12M15 6v12"/>"#;
    PLAY "play" r#"<path d="M8 5.5v13l10-6.5z"/>"#;
    CHECK "check" r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#;
    CLOSE "close" r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#;
    PLUS "plus" r#"<path d="M12 5v14M5 12h14"/>"#;
    UNDO "undo" r#"<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#;
    ARC "arc" r#"<path d="M12 3a9 9 0 0 1 9 9"/>"#;
    ALERT "alert" r#"<path d="M12 3.5l9.5 16.5h-19z"/><path d="M12 10v4.5M12 17.2v.01"/>"#;
    SEARCH "search" r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#;
    UP "up" r#"<path d="M12 19V5M6 11l6-6 6 6"/>"#;
    TRASH "trash" r#"<path d="M4 7h16M10 7V4.5h4V7M6.5 7l1 13h9l1-13"/>"#;
    PEN "pen" r#"<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>"#;
    REPHRASE "rephrase" r#"<path d="M20 11a8 8 0 0 0-14.3-4.9L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.9L20 16M20 20v-4h-4"/>"#;
    SHORTEN "shorten" r#"<path d="M4 7h16M4 12h10M4 17h6M17 14l3 3-3 3"/>"#;
    BRIEFCASE "briefcase" r#"<rect x="3" y="7" width="18" height="13" rx="2.5"/><path d="M9 7V5.5A1.5 1.5 0 0 1 10.5 4h3A1.5 1.5 0 0 1 15 5.5V7M3 13h18"/>"#;
    SMILE "smile" r#"<circle cx="12" cy="12" r="9"/><path d="M8.5 14.5a4.5 4.5 0 0 0 7 0M9 9.5v.01M15 9.5v.01"/>"#;
    EXPAND "expand" r#"<path d="M4 6h16M4 10h16M4 14h16M4 18h11"/>"#;
    GLOBE "globe" r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z"/>"#;
    LINES "lines" r#"<path d="M5 6h14M5 10h14M5 14h9M5 18h6"/>"#;
    BULLETS "bullets" r#"<path d="M9.5 6H20M9.5 12H20M9.5 18H20M4.5 6h.01M4.5 12h.01M4.5 18h.01"/>"#;
    BULB "bulb" r#"<path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9V16h7v-2.1A6 6 0 0 0 12 3z"/>"#;
    PROMPT "prompt" r#"<path d="M5 8l4 4-4 4M12 16h7"/>"#;
    ARROW "arrow" r#"<path d="M7 17L17 7M8 7h9v9"/>"#;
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

/// Fade and lift in, as a page or a toast arrives.
pub fn rise() -> Transition {
    Transition::offset(0., 8.)
        .combined(Transition::opacity())
        .springs(motion::pair::GLIDE)
}
/// Grow out of the pointer, as a popover does.
pub fn pop() -> Transition {
    Transition::scale(0.92)
        .combined(Transition::opacity())
        .springs(motion::pair::POP)
}

pub fn label(p: Paint, s: impl Into<String>) -> El {
    text(s.into()).font(type_::BODY).color(p.t.text)
}
pub fn strong(p: Paint, s: impl Into<String>) -> El {
    text(s.into()).font(STRONG).color(p.t.text)
}
pub fn note(p: Paint, s: impl Into<String>) -> El {
    text(s.into())
        .font(CAPTION)
        .color(p.t.text_secondary)
        .wrap()
}
pub fn line() -> El {
    row().gap(8.).center_y()
}
pub fn glyph(p: Paint, i: &'static Icon, size: f32) -> El {
    icon(i, size).color(p.t.text_secondary)
}
/// The brand tile: the wheel on the accent gradient.
pub fn logo(p: Paint, size: f32) -> El {
    el().size(size, size)
        .radius(size * 0.28)
        .center()
        .fill(p.accent)
        .linear_gradient(2.4, [(0., p.accent), (1., p.accent2)])
        .shadow(size * 0.08, size * 0.3, p.accent.alpha(0.35))
        .child(icon(&WHEEL, size * 0.62).color(Color::WHITE))
}

fn base<M>(name: &str, f: impl IntoPressHandler<M>) -> El {
    row()
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .center()
        .gap(6.)
        .h(30.)
        .px(12.)
        .radius(8.)
        .press_scale(0.96)
        .on_press(f)
}
/// A quiet button on the control track.
pub fn button<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    base(&name, f)
        .fill(p.t.control_track)
        .hover_fill(p.t.control_off)
        .focus_border(p.accent)
        .border(1., Color::TRANSPARENT)
        .child(text(name).font(type_::LABEL).color(p.t.text).a11y_hidden())
}
/// The one call to action on a page.
pub fn primary<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    base(&name, f)
        .fill(p.accent)
        .linear_gradient(1.9, [(0., p.accent), (1., p.accent2)])
        .shadow(2., 8., p.accent.alpha(0.3))
        .hover_scale(1.02)
        .child(
            text(name)
                .font(type_::LABEL)
                .color(Color::WHITE)
                .a11y_hidden(),
        )
}
/// A destructive action, tinted until pressed.
pub fn danger<M>(p: Paint, name: impl Into<String>, f: impl IntoPressHandler<M>) -> El {
    let name = name.into();
    base(&name, f)
        .fill(p.danger.alpha(0.12))
        .hover_fill(p.danger.alpha(0.2))
        .child(text(name).font(type_::LABEL).color(p.danger).a11y_hidden())
}
/// A square icon button with a tooltip.
pub fn tool<M>(p: Paint, i: &'static Icon, name: &str, f: impl IntoPressHandler<M>) -> El {
    base(name, f)
        .w(28.)
        .h(28.)
        .px(0.)
        .radius(7.)
        .hover_fill(p.t.control_track)
        .help(name.to_string())
        .child(glyph(p, i, 15.))
}
/// An on/off switch with a springing knob.
pub fn switch<M>(p: Paint, name: &str, on: bool, f: impl IntoPressHandler<M>) -> El {
    let (w, h, k) = (36., 21., 17.);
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
                .fill(p.t.knob)
                .shadow(1., 3., p.t.knob_shadow),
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
    let (seg, h, pad) = (74., 28., 2.);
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
                .radius(6.)
                .on_press(move |s: &mut S| f(s, name))
                .child(
                    text(name)
                        .font(type_::LABEL)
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
        .radius(8.)
        .fill(p.t.control_track)
        .motion(motion::SNAP)
        .child(
            el().key("indicator")
                .size(seg, h - 2. * pad)
                .absolute(pad + current as f32 * seg, pad)
                .radius(6.)
                .fill(p.t.indicator)
                .shadow(1., 3., p.t.shadow)
                .lead(motion::LEAD, motion::POP),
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
        .h(28.)
        .radius(8.)
        .fill(p.t.control_track)
        .center_y()
        .child(tool(p, &MINUS, "Decrease", less))
        .child(
            text(value)
                .font(type_::MONO_CAPTION)
                .color(p.t.text)
                .min_w(64.)
                .align(rune::Align::Center),
        )
        .child(tool(p, &PLUS, "Increase", more))
}
icons! { MINUS "minus" r#"<path d="M5 12h14"/>"#; }

/// A status chip with a coloured dot.
pub fn chip(p: Paint, s: impl Into<String>, c: Color) -> El {
    row()
        .h(22.)
        .px(9.)
        .gap(6.)
        .radius(11.)
        .center_y()
        .fill(c.alpha(if p.dark { 0.16 } else { 0.12 }))
        .child(el().size(6., 6.).radius(3.).fill(c))
        .child(text(s.into()).font(type_::LABEL).color(p.t.text).truncate())
}
/// One key of a shortcut, as printed on the keyboard.
pub fn keycap(p: Paint, s: &str) -> El {
    row()
        .h(22.)
        .min_w(22.)
        .px(6.)
        .radius(5.)
        .center()
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .shadow(1., 0., p.t.edge)
        .child(text(s.to_string()).font(KEY).color(p.t.text))
}
pub fn keycaps(p: Paint, caps: &[String]) -> El {
    let mut r = row().gap(3.).center_y();
    for c in caps {
        r = r.child(keycap(p, c))
    }
    r
}
/// A spinner: an arc turning on the shared clock.
pub fn spinner(p: Paint, size: f32) -> El {
    icon(&ARC, size)
        .color(p.accent)
        .looping(LoopSpec::rotation(0.8))
}
pub fn field(
    p: Paint,
    key: &'static str,
    value: &TextEdit,
    placeholder: &str,
    edit: fn(&mut crate::State) -> &mut TextEdit,
) -> El {
    text_input(value, type_::BODY)
        .key(key)
        .label(placeholder.to_string())
        .placeholder(placeholder.to_string(), p.t.text_secondary)
        .color(p.t.text)
        .h(32.)
        .px(10.)
        .py(7.)
        .radius(8.)
        .fill(p.t.control_track)
        .border(1., p.t.card_border)
        .focus_border(p.accent)
        .on_edit(edit)
}
/// A titled group of rows on one card, separated by hairlines.
pub fn section(p: Paint, key: &str, title: &str, rows: impl IntoIterator<Item = El>) -> El {
    let mut card = col()
        .key("card")
        .py(4.)
        .radius(12.)
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .shadow(1., 2., p.t.shadow_soft);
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
        c = c.child(
            text(title.to_uppercase())
                .font(type_::SECTION.tracking(0.4))
                .color(p.t.text_secondary)
                .ml(4.),
        )
    }
    c.child(card)
}
/// A settings row: an optional icon tile, a title, an explanation and a trailing control.
pub fn item(p: Paint, title: impl Into<String>, detail: &str, control: El) -> El {
    row_of(p, None, title.into(), detail, control)
}
pub fn icon_item(
    p: Paint,
    i: &'static Icon,
    title: impl Into<String>,
    detail: &str,
    control: El,
) -> El {
    row_of(p, Some(i), title.into(), detail, control)
}
fn row_of(p: Paint, i: Option<&'static Icon>, title: String, detail: &str, control: El) -> El {
    let mut r = row().min_h(48.).px(14.).py(8.).gap(12.).center_y();
    if let Some(i) = i {
        r = r.child(
            el().size(28., 28.)
                .radius(7.)
                .center()
                .fill(p.soft)
                .child(icon(i, 15.).color(p.accent)),
        )
    }
    let mut words = col().gap(2.).grow(1.).shrink().child(label(p, title));
    if !detail.is_empty() {
        words = words.child(note(p, detail))
    }
    r.child(words).child(control)
}
