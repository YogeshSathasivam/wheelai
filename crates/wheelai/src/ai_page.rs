//! The AI page: the user's AIs in the order they run, with the ones to add (`add_ai`) below.
use super::*;
use crate::connect::Tested;
use crate::install::{instructions, setup, version_note};
use crate::logos::logo;
use crate::providers::{Link, cost_word};
use crate::reorder::{List, Reorder};
use crate::ui::*;
use ai::{Account, Kind, Why};
use rune::{El, Tx, col, el, icon, row, secret_input, text};

/// A link that opens a web page.
/// Under an AI that takes a key: a masked field to paste it into, and where to get one.
fn key_entry(s: &State, p: Paint, kind: Kind) -> El {
    let save = |s: &mut State| s.save_ai_key();
    let secret = one_line(p, secret_input(&s.key.input, BODY))
        .key("key-input")
        .label(format!("{} key", kind.name()))
        .placeholder("Paste your key", p.t.text_secondary)
        .grow(1.)
        .on_secret_edit(|s: &mut State| &mut s.key.input)
        .on_submit(move |s: &mut State, _: &mut Tx| save(s));
    let act = if s.key.check.is_some() {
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
                None => "A key is a long password the AI's maker gives you, so WheelAI can use it for you. WheelAI checks it, keeps it in your system's password store and sends it only to this AI.",
            },
        ))
        .children(matches!(s.link(kind), Link::Ready(_)).then(|| {
            note(p, "The key you have now stays until the new one works.")
        }))
        .children(how_to(p, kind));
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
        State::close_key,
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
/// Where to click for a key, for the AIs with a free allowance.
fn how_to(p: Paint, kind: Kind) -> Option<El> {
    let site = match kind {
        Kind::Groq => "Groq",
        Kind::Gemini => "Google",
        _ => return None,
    };
    let steps = [
        format!("1. Click Get a key below, and sign in to {site} for free."),
        "2. Create an API key there, and copy it.".to_string(),
        "3. Paste it here and click Save.".to_string(),
    ];
    Some(col().gap(4.).children(steps.map(|s| note(p, s))))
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
    let auto = kind == Kind::OpenRouter && s.picks(kind);
    let name = if auto {
        "Auto (free)".to_string()
    } else {
        m.name.clone()
    };
    row()
        .key(format!("model-{}", kind.id()))
        .role("button")
        .label(format!("{} model: {name}", kind.name()))
        .focusable(true)
        .h(28.)
        .pl(10.)
        .pr(8.)
        .gap(6.)
        .radius(7.)
        .center_y()
        .hover_fill(p.t.control_track)
        .press_scale(0.97)
        .help(if auto {
            format!(
                "Now {}. Checked every day, so it's always a free one.",
                m.name
            )
        } else if kind == Kind::OpenRouter {
            "Free. If that changes, WheelAI moves to another free one.".to_string()
        } else {
            format!("{} · {}", m.detail, cost_word(m.cost))
        })
        .on_press(move |s: &mut State, tx: &mut Tx| s.pick_model(kind, tx))
        .child(text(name).font(MEDIUM).color(p.t.text).a11y_hidden())
        .child(icon(&CHEVRON, 12.).color(p.t.text_secondary))
}
/// An AI on the list, with how to fix it when it can't run actions. What opens under the row
/// lines up with its name, past the drag handle when there is one.
fn provider(s: &State, p: Paint, kind: Kind, (at, of): (usize, usize), turn: usize) -> El {
    let row = provider_row(s, p, kind, (at, of), turn);
    let under = if s.key.kind == Some(kind) {
        key_entry(s, p, kind)
    } else if let Link::Failed(e) = s.link(kind) {
        if let Some(setup) = setup(kind, e.why) {
            instructions(p, kind, setup)
        } else if let Some(n) = version_note(kind, e.why).or_else(|| shared_note(kind, e.why)) {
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
/// What signing in to Anthropic through `ant` also does, said before the person signs in.
fn shared_note(kind: Kind, why: Why) -> Option<String> {
    (kind == Kind::AnthropicSignIn && why == Why::SignedOut).then(|| {
        "Signing in here signs in the ant app itself, which Anthropic's other tools on this Mac share. Use is billed to your Claude Console organization.".to_string()
    })
}
/// How far the drag handle moves a row's name along.
const GRIP_W: f32 = 28.;
/// A handle to drag the AI at place `at` of `of` to a new place, or move it with the arrow keys.
fn grip(p: Paint, kind: Kind, at: usize, of: usize) -> El {
    crate::reorder::grip(
        p,
        format!("grip-{}", kind.id()),
        kind.name(),
        (at, of),
        move |s, d| s.drag_ai(at, d),
        move |s, up| s.move_ai(kind, up),
    )
}
/// What an AI does now, from whether it runs actions and its turn: 0 goes first.
fn place(runs: bool, turn: usize) -> String {
    match (runs, turn) {
        (true, 0) => "Runs actions".to_string(),
        (true, _) => "Standing in".to_string(),
        (false, 0) => "First choice".to_string(),
        (false, _) => format!("Backup {turn}"),
    }
}
fn provider_row(s: &State, p: Paint, kind: Kind, (at, of): (usize, usize), turn: usize) -> El {
    let (detail, trailing) = match s.link(kind) {
        Link::Checking => ("Connecting…".to_string(), spinner(p, 14.)),
        Link::SigningIn => (
            "Finish signing in in your browser…".to_string(),
            line()
                .child(spinner(p, 14.))
                .child(button(p, "Open the page again", move |s: &mut State| {
                    s.sign_in(kind)
                }))
                .child(button(p, "Cancel", move |s: &mut State| {
                    s.cancel_sign_in(kind)
                })),
        ),
        Link::Failed(e) if e.why == Why::SignedOut => (
            "Not signed in".to_string(),
            button(p, "Sign in…", move |s: &mut State| s.sign_in(kind)),
        ),
        Link::Failed(e) if matches!(e.why, Why::NoKey | Why::KeyRefused) => (
            e.to_string(),
            if s.key.kind == Some(kind) {
                el()
            } else {
                button(p, "Add key…", move |s: &mut State| s.ask_key(kind))
            },
        ),
        Link::Failed(e) => (
            e.to_string(),
            button(p, "Try again", move |s: &mut State| s.refresh(kind)),
        ),
        Link::Ready(a) => (
            match a.usage.filter(|u| u.spent()) {
                Some(u) => match u.resets_at {
                    Some(r) => format!("Out of uses · back in {}", wait(r)),
                    None => "Out of uses for now".to_string(),
                },
                None if s.tired(kind) => "Resting · the next AI runs actions for now".to_string(),
                None => match s.tested(kind) {
                    Some(Tested::Running) => "Testing with a short sentence…".to_string(),
                    Some(Tested::Works(took)) => {
                        format!("Works. It answered in {:.1} seconds.", took.as_secs_f32())
                    }
                    Some(Tested::Failed(e)) => format!("The test failed. {}", e.words),
                    None => format!("{} · {}", a.label, s.billing(kind).words()),
                },
            },
            line()
                .gap(14.)
                .child(usage(p, a))
                .child(model_button(s, p, kind)),
        ),
    };
    let runs = s.route().ok().and_then(|r| r.first().map(|(k, _)| *k)) == Some(kind);
    let place = place(runs, turn);
    let more = tool(
        p,
        &DOTS,
        &format!("Test, reconnect or remove {}", kind.name()),
        move |s: &mut State, tx: &mut Tx| s.ai_menu(kind, tx),
    )
    .fill(p.t.control_track)
    .key(format!("more-{}", kind.id()));
    row()
        .key(kind.id())
        .min_h(56.)
        .pl(if of > 1 { 6. } else { 14. })
        .pr(14.)
        .py(10.)
        .gap(12.)
        .center_y()
        .child(grip(p, kind, at, of))
        .child(logo(p, kind, 20.))
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, format!("{} · {place}", kind.name())))
                .child(note(p, detail)),
        )
        .child(trailing)
        .child(more)
}
pub fn page(s: &State, p: Paint) -> Page {
    let listed = s.listed();
    let mut shown = listed.clone();
    if let Some(r) = s.reorder {
        r.apply(&mut shown)
    }
    let of = shown.len();
    // With free options first, a paid AI at the top of the list isn't the first to run.
    let turns = s.in_turn(shown.clone());
    let rows: Vec<El> = shown
        .iter()
        .enumerate()
        .map(|(at, k)| {
            let kind = *k;
            // Measured for dragging past it; nothing drawn depends on it, so no view reruns.
            let turn = turns.iter().position(|k| *k == kind).unwrap_or(at);
            let row = provider(s, p, kind, (at, of), turn).on_layout_tx(
                move |s: &mut State, [_, _, _, h], tx: &mut Tx| {
                    s.row_heights[kind.index()] = h;
                    tx.live_only()
                },
            );
            match s.reorder {
                Some(r) if Reorder::shown_at(s.reorder, List::Ais) == Some(at) => {
                    crate::reorder::lifted(p, row, r)
                }
                _ => row,
            }
        })
        .collect();
    let (check, rows) = if rows.is_empty() {
        let empty = if s.finding.is_empty() {
            "No AI yet. Add one below."
        } else {
            "Checking this computer for your AIs…"
        };
        (el(), vec![note(p, empty).key("none").px(14.).py(14.)])
    } else {
        (button(p, "Check again", State::refresh_all).h(24.), rows)
    };
    let mut order = vec![item(
        p,
        "Use free options first",
        "Try AIs covered by your plan or free before ones charged per use.",
        switch(
            p,
            "Use free options first",
            s.settings.free_first,
            |s: &mut State| s.change(|p| p.free_first = !p.free_first),
        ),
    )];
    if s.can_hurry() {
        order.push(item(
            p,
            "Faster Codex",
            "Codex answers sooner, but each action uses more of your ChatGPT plan.",
            switch(p, "Faster Codex", s.settings.fast_codex, |s: &mut State| {
                s.change(|p| p.fast_codex = !p.fast_codex)
            }),
        ))
    }
    Page::new()
        .children(crate::guide::back(s, p))
        .child(note(
            p,
            "WheelAI runs each action with the first AI on your list that can; the others are backups. Your text goes only to the one running the action.",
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
                        .child(check),
                )
                .child(group(p, "list", "", rows)),
        )
        .child(group(p, "order", "", order))
        .children(crate::add_ai::section(s, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_tests::ready;
    use crate::native_tests::scratch_state;
    #[test]
    fn a_free_ai_goes_before_a_paid_one_above_it() {
        use Kind::{Anthropic, Codex, OpenRouter};
        let (mut s, _dir) = scratch_state();
        assert!(s.settings.free_first);
        s.settings.ais = [Anthropic, Codex, OpenRouter]
            .map(|k| wheelai_core::Ai::new(k.id()))
            .into();
        s.links[Anthropic.index()] = ready("claude-haiku-5-5", None);
        s.links[Codex.index()] = ready("gpt-6-luna", None);
        s.links[OpenRouter.index()] = ready("a/b:free", None);
        // Free ones and plans keep the list's order between them.
        assert_eq!(s.in_turn(s.listed()), [Codex, OpenRouter, Anthropic]);
        assert_eq!(s.route().unwrap()[0].0, Codex);
        assert_eq!(s.preferred(), Some(Codex));
        assert_eq!(place(true, 0), "Runs actions");
        assert_eq!(place(false, 2), "Backup 2");
        s.settings.free_first = false;
        assert_eq!(s.in_turn(s.listed()), [Anthropic, Codex, OpenRouter]);
    }
}
