//! The overlay's status capsules: how an action went, with Orbit's mood, and the one step that
//! moves on from it (Undo, Copy result, or the fix for a message).
use crate::mascot::{Mood, coral, orbit};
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
}
impl Fix {
    /// The step for one of WheelAI's own messages; anything else offers none.
    pub fn of(msg: &str) -> Option<Fix> {
        if msg.starts_with("Allow Accessibility") || msg == "Accessibility unavailable" {
            Some(Fix::Access)
        } else if msg == "WheelAI paused" {
            Some(Fix::Resume)
        } else if ["Codex", "Copilot", "the AI", "Choose a model", "Provider"]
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
        }
    }
}
/// The capsule for a status mode: Orbit, a few words and at most one action.
pub fn capsule(panel: &Panel, p: Paint) -> El {
    match &panel.mode {
        Mode::Busy(name) => pill(
            p,
            "busy",
            face(Mood::Thinking),
            &format!("{name}…"),
            Some(small(p, "Cancel", |p: &mut Panel| p.cancel())),
        ),
        Mode::Done => pill(
            p,
            "done",
            countdown(face(Mood::Happy), panel.undo.as_ref()),
            "Replaced",
            Some(undo(p, panel.undo_left.as_ref())),
        ),
        Mode::Copy(result) => pill(
            p,
            "copy",
            face(Mood::Idle),
            "This field can't be edited",
            Some(copy(p, result)),
        ),
        Mode::Failed(m, result) => pill(p, "failed", face(Mood::Oops), m, Some(copy(p, result))),
        Mode::Copied => pill(
            p,
            "copied",
            face(Mood::Happy),
            "Copied. Paste it with ⌘V.",
            None,
        ),
        Mode::Message(m, fix) => {
            let mood = match m.as_str() {
                "WheelAI paused" => Mood::Sleepy,
                "WheelAI resumed" => Mood::Happy,
                _ if m.starts_with("Already looks good") => Mood::Happy,
                _ => Mood::Oops,
            };
            let step = fix.map(|f| {
                small(p, f.label(), move |p: &mut Panel| {
                    p.app.update(move |s, _| s.fix(f))
                })
            });
            pill(p, "message", face(mood), m, step)
        }
        _ => el(),
    }
}
/// A compact status capsule: a mark, a few words and at most one action.
fn pill(p: Paint, key: &str, mark: El, words: &str, action: Option<El>) -> El {
    let mut r = glass(p, row())
        .key(key)
        .role("status")
        .h(54.)
        .pl(5.)
        .pr(if action.is_some() { 9. } else { 18. })
        .gap(10.)
        .radius(27.)
        .center_y()
        .transition(pop())
        .child(mark)
        .child(label(p, words).max_w(260.).truncate());
    if let Some(a) = action {
        r = r.child(a)
    }
    r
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
    orbit(FACE, mood).close_up().el().a11y_hidden().transition(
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
        assert_eq!(
            Fix::of("Allow Accessibility for WheelAI in System Settings"),
            Some(Fix::Access)
        );
        assert_eq!(Fix::of("WheelAI paused"), Some(Fix::Resume));
        assert_eq!(Fix::of("Select some text first"), None);
        assert_eq!(Fix::of("Text changed. Original kept."), None);
    }
}
