//! The overlay's status capsules: how an action went, with Orbit's mood, and the one step that
//! moves on from it (Undo, Copy result, or the fix for a message).
use crate::bubble::Side;
use crate::mascot::{Cheer, Mood, coral, ink, mint, orbit};
use crate::panel::{Mode, Panel, glass};
use crate::ui::*;
use rune::{El, LiveText, Shape, Spring, SpringPair, Transition, Tween, Tx, el, row};

/// The step a message offers, so it isn't a dead end.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fix {
    /// Open the AI page: an AI is missing, signed out, out of usage or unreachable.
    Ai,
    /// Ask macOS for Accessibility.
    Access,
    Resume,
    /// Restart into the update that's waiting.
    Restart,
}
impl Fix {
    /// The step for one of WheelAI's own messages; anything else offers none.
    pub fn of(msg: &str) -> Option<Fix> {
        if msg.starts_with("Allow Accessibility") || msg == "Accessibility unavailable" {
            Some(Fix::Access)
        } else if msg == "WheelAI paused" {
            Some(Fix::Resume)
        } else if msg.ends_with(crate::update::RESTART) {
            Some(Fix::Restart)
        } else if [
            "Codex",
            "Copilot",
            "Antigravity",
            "OpenRouter",
            "Groq",
            "Gemini",
            "OpenAI",
            "Anthropic",
            "the ant app",
            "ant signature",
            "ant auth login",
            "Mistral",
            "DeepSeek",
            "xAI",
            "Cloudflare",
            "Your service",
            "your service's",
            "the AI",
            "Choose a model",
            "Provider",
        ]
        .iter()
        .any(|w| msg.contains(w))
        {
            Some(Fix::Ai)
        } else {
            None
        }
    }
    fn label(self) -> &'static str {
        match self {
            Fix::Ai => "Open AI settings",
            Fix::Access => "Allow…",
            Fix::Resume => "Resume",
            Fix::Restart => "Restart",
        }
    }
}
/// The capsule in its window, against the side of the screen it shows at, so it grows inwards.
pub fn beside(panel: &Panel, p: Paint) -> El {
    let room = row().w_full().h_full().center_y().px(crate::bubble::ROOM);
    let room = match panel.side {
        Side::Left => room,
        Side::Right => room.child(rune::spacer()),
        Side::Bottom | Side::Top => room.justify_center(),
    };
    room.child(crate::bubble::hold(capsule(panel, p)))
}
/// The capsule for a status mode: Orbit, a few words and at most one action.
fn capsule(panel: &Panel, p: Paint) -> El {
    match &panel.mode {
        Mode::Busy(id, name) => pill(
            p,
            "busy",
            badge(p, face(Mood::Thinking), action_icon(id, &panel.own), id),
            words(p, &crate::reaction::busy_words(id, name, panel.phase)),
            Some(small(p, "Cancel", |p: &mut Panel| p.cancel())),
        ),
        Mode::Done(what, cheer) => pill(
            p,
            "done",
            countdown(cheering(*cheer), panel.undo.as_ref()),
            words(p, what),
            Some(undo(p, panel.undo_left.as_ref())),
        ),
        Mode::Copy(result) => pill(
            p,
            "copy",
            face(Mood::Puzzled),
            words(p, "This field can't be edited"),
            Some(copy(p, result)),
        ),
        Mode::Failed(m, result) => pill(
            p,
            "failed",
            face(Mood::Oops),
            words(p, m),
            Some(copy(p, result)),
        ),
        Mode::Copied => pill(
            p,
            "copied",
            cheering(Cheer::Wink),
            words(p, crate::os::COPIED),
            None,
        ),
        Mode::Message(m, fix) => {
            let mood = crate::reaction::mood(m);
            let step = fix.map(|f| {
                small(p, f.label(), move |p: &mut Panel| {
                    p.app.update(move |s, _| s.fix(f))
                })
            });
            let mark = if mood == Mood::Happy {
                cheering(Cheer::Wink)
            } else {
                face(mood)
            };
            pill(p, "message", mark, words(p, m), step)
        }
        Mode::Updating(progress) => pill(
            p,
            "updating",
            face(Mood::Thinking),
            label(p, progress.get().to_string()).live_text_reflow(progress),
            Some(small(p, "Hide", |p: &mut Panel| {
                p.app.update(|s, _| s.hide_update())
            })),
        ),
        _ => el(),
    }
}
/// A capsule's height.
pub const PILL: f32 = 54.;
/// A compact status capsule: a mark, a few words and at most one action.
fn pill(p: Paint, key: &str, mark: El, words: El, action: Option<El>) -> El {
    let mut r = glass(p, row())
        .key(key)
        .role("status")
        .h(PILL)
        .pl(5.)
        .pr(if action.is_some() { 9. } else { 18. })
        .gap(10.)
        .radius(PILL / 2.)
        .center_y()
        .transition(pop())
        .child(mark)
        .child(words);
    if let Some(a) = action {
        r = r.child(a)
    }
    r
}
/// A capsule's words, keyed by what they say so a change slides the new words in.
fn words(p: Paint, s: &str) -> El {
    label(p, s.to_string())
        .key(format!("words-{s}"))
        .max_w(260.)
        .max_lines(2)
        .transition(
            Transition::asymmetric(
                Transition::offset(0., 8.).combined(Transition::opacity()),
                Transition::opacity(),
            )
            .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
}
/// The running action's icon on a mint chip at Orbit's corner, so it's clear what's being done.
fn badge(p: Paint, face: El, glyph: &'static rune::Icon, id: &str) -> El {
    let chip = 20.;
    // Beside the face rather than in it, which clips to its round plate.
    el().size(FACE, FACE).child(face).child(
        el().absolute(FACE - chip + 4., FACE - chip + 4.)
            .size(chip, chip)
            .radius(chip / 2.)
            .center()
            .fill(mint())
            .border(1.5, p.t.bg)
            .a11y_hidden()
            .transition(pop())
            .enter_delay(0.12)
            .child(
                rune::icon(glyph, 11.)
                    .matched(format!("act-{id}"))
                    .color(ink()),
            ),
    )
}
/// Orbit's size in a capsule, close up so its expression reads.
const FACE: f32 = 44.;
/// A linear track from a full Undo ring to none, over `seconds`.
pub fn undo_track(seconds: u64) -> Tween<[f32; 2]> {
    Tween::linear([0., 1.], [0., 0.], std::time::Duration::from_secs(seconds))
}
/// A coral ring round Orbit's face, in the gap inside its wedges, that drains as the Undo time
/// runs out.
fn countdown(face: El, undo: Option<&Tween<[f32; 2]>>) -> El {
    let Some(undo) = undo else { return face };
    let s = FACE;
    face.child(
        el().absolute(0., 0.)
            .size(s, s)
            .a11y_hidden()
            .shape(Shape::new().view_box(200., 200.).stroke_svg(
                "M100 25A75 75 0 0 1 100 175A75 75 0 0 1 100 25",
                1.7,
                rune::shape::LineCap::Round,
                coral(),
            ))
            .live_trim(undo),
    )
}
/// Orbit in a status capsule, showing how the action is going.
fn face(mood: Mood) -> El {
    mark(orbit(FACE, mood).close_up().el())
}
/// Orbit acting out what was just done.
fn cheering(cheer: Cheer) -> El {
    mark(orbit(FACE, Mood::Happy).cheer(cheer).close_up().el())
}
fn mark(e: El) -> El {
    e.a11y_hidden().transition(
        Transition::scale(0.4)
            .combined(Transition::opacity())
            .springs(SpringPair::new(Spring::new(0.4, 0.3), LEAVE)),
    )
}
/// The words on the Undo button for `seconds` left.
pub fn undo_words(seconds: u64) -> String {
    format!("Undo ({seconds}s)")
}
/// Undo, counting down the seconds it has left.
fn undo(p: Paint, left: Option<&LiveText>) -> El {
    let restore = |p: &mut Panel| p.app.update(|s, _| s.restore());
    match left {
        Some(left) => live_button(p, "Undo", left, restore).h(30.).radius(15.),
        None => small(p, "Undo", restore),
    }
}
fn small<M>(p: Paint, name: &str, f: impl rune::IntoPressHandler<M>) -> El {
    button(p, name, f).h(30.).radius(15.)
}
/// Copies the result from the overlay itself, which is on screen whenever this button is, and
/// says whether the clipboard took it.
fn copy(p: Paint, result: &str) -> El {
    let result = result.to_string();
    small(p, "Copy result", move |_: &mut Panel, tx: &mut Tx| {
        tx.copy_then(result.clone(), |p: &mut Panel, done, _| {
            let ok = done.is_ok();
            p.app.update(move |s, _| s.copied(ok))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_messages_offer_a_fix() {
        assert_eq!(Fix::of("Install the Codex CLI"), Some(Fix::Ai));
        assert_eq!(
            Fix::of("Codex usage limit reached. Try again later."),
            Some(Fix::Ai)
        );
        assert_eq!(Fix::of("Cannot reach the AI"), Some(Fix::Ai));
        assert_eq!(Fix::of("Add your Groq key"), Some(Fix::Ai));
        // Every AI's own messages lead to the AI page, the newer ones included.
        for msg in [
            "Sign in to Antigravity",
            "Add your Mistral key",
            "DeepSeek is busy. Try again soon.",
            "xAI limit reached. Try again later.",
            "Add your Azure OpenAI details",
            "Your Cloudflare key was refused",
            "Add your service's details",
            "Your service is unreachable. Check your connection.",
            "Sign in to Anthropic",
            "Install the ant app",
            "ant signature verification failed",
            "Finish signing in in Terminal with ant auth login",
        ] {
            assert_eq!(Fix::of(msg), Some(Fix::Ai), "{msg}");
        }
        assert_eq!(
            Fix::of("Allow Accessibility for WheelAI in System Settings"),
            Some(Fix::Access)
        );
        assert_eq!(Fix::of("WheelAI paused"), Some(Fix::Resume));
        assert_eq!(
            Fix::of("WheelAI 1.2.3 is ready. Restart to use it."),
            Some(Fix::Restart)
        );
        assert_eq!(Fix::of("WheelAI is up to date"), None);
        assert_eq!(Fix::of("Select some text first"), None);
        assert_eq!(Fix::of("Text changed. Original kept."), None);
    }
}
