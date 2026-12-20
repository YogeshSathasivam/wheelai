//! The AI page: the user's AIs in the order they run, and the ones they can add.
use super::*;
use crate::install::{instructions, setup, version_note};
use crate::providers::{Link, ROW, cost_word};
use crate::ui::*;
use ai::{Account, Door, Kind};
use rune::{El, Tx, col, el, icon, row, secret_input, text};

pub fn glyph_for(kind: Kind) -> &'static rune::Icon {
    match kind {
        Kind::Codex | Kind::OpenAi => &CODEX,
        Kind::Copilot => &COPILOT,
        Kind::Gemini | Kind::Antigravity => &GOOGLE,
        Kind::OpenRouter | Kind::Azure | Kind::Cloudflare | Kind::Compatible => &CLOUD,
        Kind::Groq | Kind::Anthropic | Kind::Mistral | Kind::DeepSeek | Kind::Xai => {
            &crate::icons::KEY
        }
    }
}
/// A link that opens a web page.
fn web_link(p: Paint, words: &'static str, name: String, url: &'static str) -> El {
    text(words)
        .font(LABEL)
        .color(p.accent_text)
        .role("link")
        .label(name)
        .focusable(true)
        .press_scale(0.97)
        .on_press(move |_: &mut State, tx: &mut Tx| {
            let _ = tx.open_url(url);
        })
}
/// Under an AI that takes a key: a masked field to paste it into, and where to get one.
fn key_entry(s: &State, p: Paint, kind: Kind) -> El {
    let save = |s: &mut State| s.save_ai_key();
    let secret = secret_input(&s.key.input, BODY)
        .key("key-input")
        .label(format!("{} key", kind.name()))
        .placeholder("Paste your key", p.t.text_secondary)
        .color(p.t.text)
        .h(30.)
        .px(10.)
        .py(6.)
        .radius(7.)
        .grow(1.)
        .fill(p.t.control_track)
        .border(1., rune::Color::TRANSPARENT)
        .focus_border(p.accent)
        .on_secret_edit(|s: &mut State| &mut s.key.input)
        .on_submit(move |s: &mut State, _: &mut Tx| save(s));
    let act = if s.key.busy {
        spinner(p, 14.)
    } else {
        button(p, "Save", save)
    };
    let mut c = col()
        .key(format!("key-{}", kind.id()))
        .transition(rise())
        .gap(10.)
        .pl(44.)
        .pr(14.)
        .pb(14.)
        .child(note(
            p,
            match kind.ask() {
                Some(_) => "WheelAI checks these, then keeps them in your system's password store. Your text and key go only to this address.",
                None => "WheelAI checks the key, then keeps it in your system's password store. It's sent only to this AI.",
            },
        ));
    if let Some(ask) = kind.ask() {
        c = c.child(field(p, "key-address", &s.key.address, ask.address, |s| {
            &mut s.key.address
        }));
        if let Some(model) = ask.model {
            c = c.child(field(p, "key-model", &s.key.model, model, |s| {
                &mut s.key.model
            }));
        }
    }
    c = c.child(line().gap(8.).child(secret).child(act).child(quiet_tool(
        p,
        &CLOSE,
        "Cancel",
        |s: &mut State| s.key = Default::default(),
    )));
    if let Some(e) = s.key.error {
        c = c.child(status(p, e, p.warn))
    }
    if let Some(url) = kind.key_page() {
        c = c.child(web_link(
            p,
            "Get a key",
            format!("Get a {} key", kind.name()),
            url,
        ))
    }
    c
}
/// How long until a time `at` (seconds since 1970), in hours and minutes.
pub fn wait(at: u64) -> String {
    let m = at.saturating_sub(ai::now()).div_ceil(60).max(1);
    if m >= 60 {
        format!("{} h {} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}
/// How much of the current usage window is left, as ticks and a percentage.
fn usage(p: Paint, a: &Account) -> El {
    let Some(u) = a.usage else { return el() };
    let left = 100 - u.used.min(100);
    let mut ticks = row().gap(2.);
    for i in 0..8u8 {
        let on = (i as u32 * 100) < (left as u32 * 8);
        ticks = ticks.child(el().size(2., 11.).radius(1.).fill(if on {
            p.t.text_secondary
        } else {
            p.t.control_off
        }))
    }
    let reset = u
        .resets_at
        .filter(|r| *r > ai::now())
        .map(|r| format!("Resets in {}", wait(r)));
    let mut r = line().gap(7.).child(ticks).child(
        text(format!("{left}% left"))
            .font(SMALL)
            .color(p.t.text_secondary),
    );
    if let Some(reset) = reset {
        r = r.help(reset)
    }
    r
}
fn model_button(s: &State, p: Paint, kind: Kind) -> El {
    let Some(m) = s.model(kind) else { return el() };
    row()
        .key(format!("model-{}", kind.id()))
        .role("button")
        .label(format!("{} model: {}", kind.name(), m.name))
        .focusable(true)
        .h(28.)
        .pl(10.)
        .pr(8.)
        .gap(6.)
        .radius(7.)
        .center_y()
        .hover_fill(p.t.control_track)
        .press_scale(0.97)
        .help(format!("{} · {}", m.detail, cost_word(m.cost)))
        .on_press(move |s: &mut State, tx: &mut Tx| s.pick_model(kind, tx))
        .child(text(m.name).font(MEDIUM).color(p.t.text).a11y_hidden())
        .child(icon(&CHEVRON, 12.).color(p.t.text_secondary))
}
/// An AI on the list, with how to fix it when it can't run actions. What opens under the row
/// lines up with its name, past the drag handle when there is one.
fn provider(s: &State, p: Paint, kind: Kind, at: usize, of: usize) -> El {
    let row = provider_row(s, p, kind, at, of);
    let under = if s.key.kind == Some(kind) {
        key_entry(s, p, kind)
    } else if let Link::Failed(e) = s.link(kind) {
        if let Some(setup) = setup(kind, e) {
            instructions(p, kind, setup)
        } else if let Some(n) = version_note(kind, e) {
            note(p, n).pl(44.).pr(14.).pb(14.)
        } else {
            return row;
        }
    } else {
        return row;
    };
    col()
        .key(format!("provider-{}", kind.id()))
        .child(row)
        .child(under.ml(if of > 1 { GRIP_W } else { 0. }))
}
/// How far the drag handle moves a row's name along.
const GRIP_W: f32 = 28.;
/// A handle to drag the AI at place `at` of `of` to a new place, or move it with the arrow keys.
fn grip(p: Paint, kind: Kind, at: usize, of: usize) -> El {
    if of < 2 {
        return el();
    }
    el().key(format!("grip-{}", kind.id()))
        .role("button")
        .label(format!(
            "Move {}, place {} of {of}. Drag, or use the up and down arrow keys.",
            kind.name(),
            at + 1
        ))
        .help("Drag to change the order")
        .focusable(true)
        .size(24., 24.)
        .radius(6.)
        .center()
        .hover_fill(p.t.control_track)
        .focus_border(p.accent)
        .border(1., rune::Color::TRANSPARENT)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
            if s.drag_ai(kind, d) {
                tx.animated()
            }
        })
        .on_key(move |s: &mut State, k: &rune::KeyEvent, tx: &mut Tx| {
            let up = match k.key {
                rune::Key::Up => true,
                rune::Key::Down => false,
                _ => return false,
            };
            tx.animated();
            s.move_ai(kind, up);
            true
        })
        .child(icon(&GRIP, 14.).color(p.t.text_secondary).a11y_hidden())
}
fn provider_row(s: &State, p: Paint, kind: Kind, at: usize, of: usize) -> El {
    let (detail, trailing) = match s.link(kind) {
        Link::Checking => ("Connecting…".to_string(), spinner(p, 14.)),
        Link::SigningIn => (
            "Finish signing in in your browser…".to_string(),
            spinner(p, 14.),
        ),
        Link::Failed(e) if e.starts_with("Sign in") => (
            "Not signed in".to_string(),
            button(p, "Sign in…", move |s: &mut State| s.sign_in(kind)),
        ),
        Link::Failed(e) if e.starts_with("Add your") || e.ends_with("key was refused") => (
            e.to_string(),
            if s.key.kind == Some(kind) {
                el()
            } else {
                button(p, "Add key…", move |s: &mut State| s.ask_key(kind))
            },
        ),
        Link::Failed(e) => (
            e.to_string(),
            tool(p, &REPHRASE, "Check again", move |s: &mut State| {
                s.refresh(kind)
            }),
        ),
        Link::Ready(a) => (
            match a.usage.filter(|u| u.spent()) {
                Some(u) => match u.resets_at {
                    Some(r) => format!("Out of uses · back in {}", wait(r)),
                    None => "Out of uses for now".to_string(),
                },
                None if s.tired(kind) => "Resting · the next AI runs actions for now".to_string(),
                None => format!("{} · {}", a.label, s.billing(kind).words()),
            },
            line()
                .gap(14.)
                .child(usage(p, a))
                .child(model_button(s, p, kind)),
        ),
    };
    let runs = s.route().ok().and_then(|r| r.first().map(|(k, _)| *k)) == Some(kind);
    let place = match (runs, at) {
        (true, 0) => "Runs actions".to_string(),
        (true, _) => "Standing in".to_string(),
        (false, 0) => "First choice".to_string(),
        (false, _) => format!("Backup {at}"),
    };
    let remove = if of > 1 {
        quiet_tool(p, &CLOSE, "Remove", move |s: &mut State| s.remove_ai(kind))
    } else {
        el()
    };
    row()
        .key(kind.id())
        .min_h(56.)
        .pl(if of > 1 { 6. } else { 14. })
        .pr(14.)
        .py(10.)
        .gap(12.)
        .center_y()
        .child(grip(p, kind, at, of))
        .child(icon(glyph_for(kind), 18.).color(p.t.text))
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, format!("{} · {place}", kind.name())))
                .child(note(p, detail)),
        )
        .child(trailing)
        .child(remove)
}
/// An AI not on the list yet: what it costs, who sees the text, and how it's added.
fn addable(p: Paint, kind: Kind) -> El {
    let add = match kind.door() {
        Door::App => "Add",
        Door::Account => "Sign in…",
        Door::Key => "Add key…",
    };
    let title = if kind == Kind::OpenRouter {
        format!("{} · Free to start", kind.name())
    } else {
        kind.name().to_string()
    };
    row()
        .key(format!("add-{}", kind.id()))
        .min_h(48.)
        .px(14.)
        .py(8.)
        .gap(12.)
        .center_y()
        .child(icon(glyph_for(kind), 18.).color(p.t.text))
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, title))
                .child(note(p, kind.note()))
                .help(format!("Your text goes to {}.", kind.company())),
        )
        .child(button(p, add, move |s: &mut State| s.add_ai(kind)))
}
pub fn page(s: &State, p: Paint) -> Page {
    let listed = s.listed();
    let mut shown = listed.clone();
    if let Some(r) = s.reorder {
        r.apply(&mut shown)
    }
    let of = shown.len();
    let rows: Vec<El> = shown
        .iter()
        .enumerate()
        .map(|(at, k)| {
            let row = provider(s, p, *k, at, of);
            match s.reorder {
                Some(r) if r.kind == *k => row
                    .offset(0., r.dy - (r.to as f32 - r.from as f32) * ROW)
                    .raise()
                    .fill(p.t.card)
                    .radius(10.)
                    .shadow(8., 24., p.t.shadow),
                _ => row,
            }
        })
        .collect();
    let mut page = Page::new()
        .child(note(
            p,
            "WheelAI runs each action with the first AI on your list that can. Your text goes only to the one running the action.",
        ))
        .child(
            col()
                .key("providers")
                .gap(8.)
                .child(
                    row()
                        .justify_between()
                        .center_y()
                        .child(heading(p, "Your AIs"))
                        .child(button(p, "Check again", State::refresh_all).h(24.)),
                )
                .child(group(p, "list", "", rows)),
        )
        .child(group(
            p,
            "order",
            "",
            [item(
                p,
                "Use free options first",
                "Try AIs covered by your plan or free before ones charged per use.",
                switch(
                    p,
                    "Use free options first",
                    s.settings.free_first,
                    |s: &mut State| s.change(|p| p.free_first = !p.free_first),
                ),
            )],
        ));
    let more: Vec<El> = Kind::ALL
        .into_iter()
        .filter(|k| !listed.contains(k))
        .map(|k| addable(p, k))
        .collect();
    if !more.is_empty() {
        page = page.child(group(p, "add", "Add an AI", more))
    }
    page
}
