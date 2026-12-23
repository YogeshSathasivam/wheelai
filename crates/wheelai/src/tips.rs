//! Home once setup is done: Orbit greets you for the time of day, and a tip teaches one thing
//! at a time, a new one each time the window opens. Also Orbit's replies to being tapped.
use crate::mascot::{Cheer, Mood, orbit};
use crate::ui::*;
use crate::views::{binding, keys, opener};
use crate::{State, Tab};
use rune::{El, Icon, LocalTime, SpringPair, Transition, col, el, text, tok::motion};

/// A tip: its icon, title, words and, when it has one, the page that does it.
struct Tip {
    icon: &'static Icon,
    title: &'static str,
    words: fn(&State) -> String,
    open: Option<(&'static str, Tab)>,
}
const TIPS: [Tip; 9] = [
    Tip {
        icon: &KEYBOARD,
        title: "Keys on the wheel",
        words: |_| {
            "Press an action's number to run it, or go round the wheel with the arrow keys.".into()
        },
        open: None,
    },
    Tip {
        icon: &PEN,
        title: "Your own actions",
        words: |_| {
            "Save an instruction you use often, like “make it sound like me”, and give it a place on the wheel.".into()
        },
        open: Some(("Open Actions", Tab::Actions)),
    },
    Tip {
        icon: &UNDO,
        title: "Undo is always there",
        words: |s| {
            format!(
                "Changed your mind? Undo brings the original back for {} seconds after a rewrite.",
                s.settings.undo_seconds
            )
        },
        open: None,
    },
    Tip {
        icon: &GLOBE,
        title: "Translate remembers",
        words: |_| "The languages you use most come first, each with its own name.".into(),
        open: None,
    },
    Tip {
        icon: &CLICK,
        title: "The floating button",
        words: |_| "Turn it on to open the wheel with a click next to the text you select.".into(),
        open: Some(("Open Shortcuts", Tab::Shortcuts)),
    },
    Tip {
        icon: &LINES,
        title: "Prefer a list?",
        words: |_| "Show actions as a list instead of the wheel.".into(),
        open: Some(("Open Actions", Tab::Actions)),
    },
    Tip {
        icon: &REPHRASE,
        title: "Rephrase in one go",
        words: |s| match binding(s, "rephrase") {
            Some(k) => format!(
                "Press {} to rephrase straight away, without the wheel.",
                k.join(" ")
            ),
            None => "Give Rephrase a shortcut to use it straight away, without the wheel.".into(),
        },
        open: None,
    },
    Tip {
        icon: &SHORTEN,
        title: "A shortcut for any action",
        words: |_| "Give Shorten, Translate or one of your own actions its own shortcut.".into(),
        open: Some(("Open Shortcuts", Tab::Shortcuts)),
    },
    Tip {
        icon: &PROHIBIT,
        title: "Keep it out of some apps",
        words: |_| "Add apps under Never use in, and WheelAI stays quiet in them.".into(),
        open: Some(("Open Settings", Tab::Settings)),
    },
];

/// Hello for the hour, on this computer's clock.
fn hello(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Working late?",
    }
}
fn hour() -> u32 {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    LocalTime::at(ms).hour
}

/// Orbit and a greeting, with the shortcut to remember. Tapping Orbit gets a reply.
pub fn greeting(s: &State, p: Paint, mood: Mood) -> El {
    let (tapped, cheer) = boop(s.boops);
    let (verb, caps) = opener(s, true);
    let tapped = if s.boop_at.is_some() { tapped } else { mood };
    line()
        .key("greeting")
        .gap(16.)
        .child(tappable(
            orbit(64., tapped).square().cheer(cheer).boop(s.boops).el(),
        ))
        .child(
            col()
                .gap(5.)
                .child(text(hello(hour())).font(HEADLINE).color(p.t.text))
                .child(
                    line()
                        .gap(6.)
                        .child(note(p, format!("Select text in any app and {verb}")))
                        .children(keys(p, caps)),
                ),
        )
}
/// Today's tip, with a button to the page that does it and one for the next tip.
pub fn tip(s: &State, p: Paint) -> El {
    let i = s.tip % TIPS.len();
    let t = &TIPS[i];
    let n = TIPS.len();
    // Back and forward live on the title row; the card holds only the tip's own button.
    let title = line()
        .key("tip-title")
        .gap(4.)
        .child(heading(p, "Tip").grow(1.))
        .child(quiet_tool(
            p,
            &BACK,
            "Previous tip",
            move |s: &mut State| {
                s.tip = (s.tip + n - 1) % n;
                s.tip_back = true
            },
        ))
        .child(quiet_tool(p, &FORWARD, "Next tip", move |s: &mut State| {
            s.tip = (s.tip + 1) % n;
            s.tip_back = false
        }));
    let words = col()
        .gap(2.)
        .grow(1.)
        .shrink()
        .child(label(p, t.title))
        .child(note(p, (t.words)(s)));
    let body = line()
        .key(format!("tip-{i}"))
        .min_h(56.)
        .px(14.)
        .py(10.)
        .gap(12.)
        .transition(
            Transition::asymmetric(
                Transition::offset(if s.tip_back { -14. } else { 14. }, 0.)
                    .combined(Transition::opacity()),
                Transition::opacity(),
            )
            .springs(SpringPair::new(GLIDE, LEAVE)),
        )
        .child(
            el().size(32., 32.)
                .radius(16.)
                .center()
                .fill(p.accent.alpha(if p.dark { 0.16 } else { 0.12 }))
                .a11y_hidden()
                .child(rune::icon(t.icon, 17.).color(p.accent)),
        )
        .child(words);
    let body = match t.open {
        Some((label, tab)) => body.child(button(p, label, move |s: &mut State| s.go(tab))),
        None => body,
    };
    col()
        .key("tip")
        .gap(8.)
        .child(title)
        .child(group(p, "tip-card", "", [body]))
}

/// Orbit's reply to the `n`th tap: a different move each time, dizzy every tenth, and a nap
/// every twenty-fifth.
pub fn boop(n: u32) -> (Mood, Cheer) {
    const MOVES: [Cheer; 8] = [
        Cheer::Spin,
        Cheer::Wink,
        Cheer::Hop,
        Cheer::Squish,
        Cheer::Hearts,
        Cheer::Puff,
        Cheer::Nod,
        Cheer::Straighten,
    ];
    match n {
        0 => (Mood::Idle, Cheer::Spin),
        _ if n.is_multiple_of(25) => (Mood::Sleepy, Cheer::Spin),
        _ if n.is_multiple_of(10) => (Mood::Puzzled, Cheer::Spin),
        // Dizzy: two quick turns.
        _ if n % 10 == 9 => (Mood::Happy, Cheer::Globe),
        _ => (Mood::Happy, MOVES[(n as usize - 1) % MOVES.len()]),
    }
}
/// What Orbit says at a tapping milestone, if anything.
pub fn boop_words(n: u32) -> Option<&'static str> {
    match n {
        0 => None,
        _ if n.is_multiple_of(25) => Some("Okay, nap time."),
        _ if n.is_multiple_of(10) => Some("Whoa, the room's spinning…"),
        _ if n % 10 == 9 => Some("Wheee!"),
        _ => None,
    }
}
/// Orbit replies as to a tap, skipping the dizzy and sleepy milestones, to show off a newly
/// picked personality.
pub fn show_off(s: &mut State) {
    s.boops += 1;
    while boop(s.boops).0 != Mood::Happy {
        s.boops += 1
    }
    s.boop_at = Some(std::time::Instant::now())
}
/// Orbit as a button that counts taps.
pub fn tappable(e: El) -> El {
    // Minimal holds still, so taps get nothing to answer with.
    if crate::mascot::personality() == crate::mascot::Personality::Minimal {
        return e;
    }
    e.role("button")
        .label("Orbit, the WheelAI mascot")
        .help("Tap Orbit")
        .focusable(true)
        .hover_scale(1.05)
        .press_scale(0.94)
        .motion(motion::POP)
        .on_press(|s: &mut State| {
            s.boops += 1;
            s.boop_at = Some(std::time::Instant::now())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn greetings_follow_the_clock() {
        assert_eq!(hello(7), "Good morning");
        assert_eq!(hello(13), "Good afternoon");
        assert_eq!(hello(19), "Good evening");
        assert_eq!(hello(2), "Working late?");
    }
    #[test]
    fn taps_build_to_milestones() {
        assert_eq!(boop(1), (Mood::Happy, Cheer::Spin));
        assert_eq!(boop(2), (Mood::Happy, Cheer::Wink));
        assert_eq!(boop(9), (Mood::Happy, Cheer::Globe));
        assert_eq!(boop(10).0, Mood::Puzzled);
        assert_eq!(boop(25).0, Mood::Sleepy);
        assert_eq!(boop_words(25), Some("Okay, nap time."));
        assert_eq!(boop_words(3), None);
    }
}
