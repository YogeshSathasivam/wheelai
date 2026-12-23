//! Shared look for every WheelAI surface: Orbit's palette, one type scale, line icons, motion
//! and a small set of controls.
use rune::{
    Align, Color, El, Icon, IntoPressHandler, LiveText, LoopSpec, Spring, SpringPair, TextEdit,
    Transition, Tx, col, el, icon, row, text, text_input,
    tok::{TextStyle, motion},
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

mod action_icons;
mod contrast;
mod dialog;
pub(crate) mod paint;
pub use crate::icons::*;
pub use action_icons::*;
pub use contrast::for_system;
pub use dialog::*;
pub use paint::*;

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
