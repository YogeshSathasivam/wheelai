//! The guided setup on Home, one step at a time with Orbit: a welcome, letting WheelAI reach other
//! apps' text (on Windows, checking the shortcut), connecting an AI, WheelAI testing it, and a
//! first rewrite.
//!
//! Which step shows follows from what's done, wherever it was done (System Settings, the AI page,
//! the overlay), so there's no place to lose: setup left for later goes on where it was. It ends
//! only once an AI has answered.
use super::*;
use crate::connect::Tested;
use crate::mascot::{Mood, orbit};
use crate::providers::Link;
use crate::ui::*;
use ai::Kind;
use rune::{El, col, el, row, text};

/// How long Orbit cheers a step once it's done.
const CHEER: Duration = Duration::from_millis(3500);
const FREE: Kind = Kind::OpenRouter;

#[derive(Default)]
pub struct Guide {
    /// Whether someone already set up asked to go through it again.
    pub again: bool,
    /// Whether the welcome was read.
    begun: bool,
    /// The steps done, and when the latest one was, so Orbit can cheer it.
    seen: Option<usize>,
    cheer: Option<Instant>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Welcome,
    Reach,
    Connect,
    Test,
    Rewrite,
    Done,
}
/// The steps that count, after the welcome.
const STEPS: usize = 4;

/// Whether an AI's answer is still on its way.
fn checking(s: &State) -> bool {
    !s.finding.is_empty()
        || s.listed()
            .into_iter()
            .any(|k| matches!(s.link(k), Link::Checking))
}
/// The AI whose sign-in is waiting for the browser.
fn signing_in(s: &State) -> Option<Kind> {
    s.listed()
        .into_iter()
        .find(|k| matches!(s.link(*k), Link::SigningIn))
}
/// The AI that would run an action now.
fn runs(s: &State) -> Option<Kind> {
    s.route().ok().and_then(|r| r.first().map(|(k, _)| *k))
}
fn done(s: &State) -> [bool; STEPS] {
    let reach = if cfg!(windows) {
        s.heard_shortcut
    } else {
        s.trusted
    };
    let runs = runs(s);
    let works = runs.is_some_and(|k| matches!(s.tested(k), Some(Tested::Works(_))));
    [
        reach || (cfg!(windows) && s.tried),
        runs.is_some(),
        works || s.tried,
        s.tried,
    ]
}
/// Whether the setup can be left. WheelAI is no use without an AI, so not before one has answered;
/// only the first rewrite can be skipped. Someone going through it again who still has an AI can
/// leave any time.
fn can_skip(s: &State) -> bool {
    step(s) == Step::Rewrite || (s.guide.again && s.route().is_ok())
}
/// The step someone is at: the first that isn't done.
pub fn step(s: &State) -> Step {
    let done = done(s);
    if !s.guide.begun && (s.guide.again || !done[0]) {
        return Step::Welcome;
    }
    match done.iter().position(|d| !d) {
        Some(0) => Step::Reach,
        Some(1) => Step::Connect,
        Some(2) => Step::Test,
        Some(_) => Step::Rewrite,
        None => Step::Done,
    }
}

impl State {
    /// Whether Home shows the guided setup.
    pub fn setting_up(&self) -> bool {
        !self.settings.onboarding_done || self.guide.again
    }
    /// Whether a first setup still has no AI that has answered, so there's nothing to run yet.
    pub fn needs_setup(&self) -> bool {
        !self.settings.onboarding_done && !matches!(step(self), Step::Rewrite | Step::Done)
    }
    /// Goes through the setup once more. Every setting and AI stays as it is.
    pub fn set_up_again(&mut self) {
        self.guide = Guide {
            again: true,
            ..Guide::default()
        };
        self.tried = false;
        for kind in Kind::ALL {
            self.set_tested(kind, None)
        }
        self.go(Tab::Home)
    }
    /// Moves the setup along: notices a step done since the last tick, tests the AI once its step
    /// is up, and ends Orbit's cheer when it's over.
    pub fn track_first_run(&mut self) -> bool {
        if !self.setting_up() {
            return false;
        }
        if self.tab == Tab::Home
            && step(self) == Step::Test
            && self.app.is_some()
            && !snapshot()
            && let Some(kind) = runs(self)
            && self.tested(kind).is_none()
        {
            self.test_ai(kind);
            return true;
        }
        let n = done(self).iter().filter(|d| **d).count();
        match (self.guide.seen, self.guide.cheer) {
            // What was already done at launch isn't news.
            (None, _) => {
                self.guide.seen = Some(n);
                false
            }
            (Some(seen), _) if n > seen => {
                self.guide.seen = Some(n);
                self.guide.cheer = Some(Instant::now());
                true
            }
            (Some(seen), _) if n < seen => {
                self.guide.seen = Some(n);
                true
            }
            (_, Some(at)) if at.elapsed() >= CHEER => {
                self.guide.cheer = None;
                true
            }
            _ => false,
        }
    }
    /// Ends the setup; Home then shows status instead, and after a first run the window steps
    /// aside. WheelAI opens at login from here on, unless that was switched off along the way.
    fn finish_setup(&mut self) {
        if self.guide.again {
            self.guide.again = false;
            return;
        }
        self.change(|p| p.onboarding_done = true);
        if self.settings.onboarding_done {
            let h = self.handle();
            h.set_dock_icon(false);
            h.hide();
            if self.settings.login {
                self.start_at_login()
            }
        }
    }
    /// The way in for someone with no AI: a free OpenRouter account.
    fn start_free(&mut self) {
        if !self.listed().contains(&FREE) {
            self.add_ai(FREE)
        } else if !matches!(self.link(FREE), Link::Ready(_) | Link::SigningIn) {
            self.sign_in(FREE)
        }
    }
}

impl State {
    /// The way in for someone who pays for ChatGPT.
    fn use_chatgpt(&mut self) {
        if self.listed().contains(&Kind::ChatGpt) {
            self.sign_in(Kind::ChatGpt)
        } else {
            self.add_ai(Kind::ChatGpt)
        }
    }
}

/// Orbit, how far along the setup is, and a bar that fills.
fn hero(s: &State, p: Paint, at: Step) -> El {
    let n = done(s).iter().filter(|d| **d).count();
    let mood = if at == Step::Done || s.guide.cheer.is_some() {
        Mood::Happy
    } else if s.stage == workflow::Stage::Busy || at == Step::Test {
        Mood::Thinking
    } else {
        Mood::Idle
    };
    let words = match at {
        Step::Welcome => "A few minutes, and nothing to pay.".to_string(),
        Step::Done => "Setup is complete.".to_string(),
        _ => format!("Step {} of {STEPS}", (at as usize).min(STEPS)),
    };
    let bar = row()
        .key("progress")
        .h(4.)
        .w_full()
        .radius(2.)
        .fill(p.t.separator)
        .clip_rounded(2.)
        .motion(GLIDE)
        .child(el().grow(n as f32).h_full().radius(2.).fill(p.good))
        .child(el().grow((STEPS - n) as f32));
    row()
        .gap(18.)
        .center_y()
        .child(
            orbit(72., mood)
                .square()
                .boop(s.guide.seen.unwrap_or_default() as u32)
                .el()
                .a11y_hidden(),
        )
        .child(
            col()
                .gap(8.)
                .grow(1.)
                .shrink()
                .child(note(p, words.clone()).key(words).transition(pop()))
                .child(bar),
        )
}
/// One step's card: what it is, why, and the one thing to do next.
fn card(p: Paint, key: &str, title: &str, why: impl Into<String>, rest: Vec<El>) -> El {
    col()
        .key(format!("guide-{key}"))
        .transition(rise())
        .gap(14.)
        .padding(20.)
        .radius(10.)
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .child(
            text(title.to_string())
                .font(HEADLINE)
                .color(p.t.text)
                .wrap(),
        )
        .child(label(p, why).wrap())
        .children(rest)
}
fn numbered(p: Paint, steps: &[&str]) -> El {
    let steps = steps.iter().enumerate();
    col()
        .gap(5.)
        .children(steps.map(|(i, words)| note(p, format!("{}. {words}", i + 1))))
}
fn waiting(p: Paint, words: &str) -> El {
    line().gap(8.).child(spinner(p, 14.)).child(note(p, words))
}
fn open_ais(p: Paint, name: &str) -> El {
    button(p, name, |s: &mut State| s.go(Tab::Ai)).key("open-ais")
}

fn welcome(p: Paint) -> El {
    let example = col()
        .gap(6.)
        .child(note(p, "You write: “hey can u send the report by 5 thx”"))
        .child(note(
            p,
            "WheelAI makes it: “Hi, could you please send the report by 5? Thank you.”",
        ));
    let start = primary(p, "Start", |s: &mut State| s.guide.begun = true);
    card(
        p,
        "welcome",
        "Welcome to WheelAI",
        "Select text in any app, press a shortcut, and WheelAI rewrites it in place: clearer, shorter, friendlier or in another language. You can always undo.",
        vec![example, line().child(start)],
    )
}
fn reach(s: &State, p: Paint) -> El {
    if cfg!(windows) {
        let (words, action) = crate::welcome::shortcut(s, p);
        return card(
            p,
            "reach",
            "Check your shortcut",
            words,
            vec![line().child(action)],
        );
    }
    let steps = if s.asked_access {
        // The entry of a build signed differently stays switched on but doesn't match.
        numbered(
            p,
            &[
                "Find WheelAI in the list that opened, and switch it on.",
                "Come back here. This step goes by itself.",
                "Already on? Select WheelAI, click −, then click Allow… again.",
            ],
        )
    } else {
        numbered(
            p,
            &[
                "Click Allow…, then Open System Settings.",
                "Switch WheelAI on in the list.",
                "Come back here. This step goes by itself.",
            ],
        )
    };
    card(
        p,
        "reach",
        "Let WheelAI work in your apps",
        "macOS calls this Accessibility. WheelAI needs it to read the text you select and put the rewrite in its place. It reads only what you select, when you ask.",
        vec![steps, line().child(primary(p, "Allow…", State::ask_trust))],
    )
}
fn connect(s: &State, p: Paint) -> El {
    if let Some(kind) = signing_in(s) {
        let steps = if kind == FREE {
            numbered(
                p,
                &[
                    "Sign in, or create a free account.",
                    "Leave the credit limit as it is, and approve WheelAI.",
                    "Come back here. WheelAI notices by itself.",
                ],
            )
        } else if kind == Kind::ChatGpt {
            numbered(
                p,
                &[
                    "Sign in with the account that has your ChatGPT plan.",
                    "Approve WheelAI.",
                    "Come back here. WheelAI notices by itself.",
                ],
            )
        } else {
            numbered(
                p,
                &[
                    "Sign in with your usual account.",
                    "Come back here. WheelAI notices by itself.",
                ],
            )
        };
        return card(
            p,
            "signing-in",
            &format!("Finish in your browser: {}", kind.short()),
            "Its sign-in page has opened in your browser.",
            [
                Some(steps),
                (kind == Kind::ChatGpt).then(|| note(p, crate::ai_page::PLAN_REFUSED)),
                Some(
                    line()
                        .child(spinner(p, 14.))
                        .child(button(p, "Open the page again", move |s: &mut State| {
                            s.sign_in(kind)
                        }))
                        .child(button(p, "Cancel", move |s: &mut State| {
                            s.cancel_sign_in(kind)
                        })),
                ),
            ]
            .into_iter()
            .flatten()
            .collect(),
        );
    }
    let mut rest = vec![];
    // Why the AI on the list can't be used, when it isn't only waiting for a sign-in.
    let trouble = s.listed().into_iter().find_map(|k| match s.link(k) {
        Link::Failed(e) if e.why != ai::Why::SignedOut => Some((k, *e)),
        _ => None,
    });
    if let Some((kind, e)) = trouble {
        rest.push(line().child(status(p, e.words, p.warn)).child(button(
            p,
            "Try again",
            move |s: &mut State| s.refresh(kind),
        )))
    }
    let free = "OpenRouter gives you about 50 rewrites a day. There's nothing to install and no key to copy, and WheelAI uses only its free models.";
    rest.push(
        col()
            .gap(10.)
            .child(note(p, free))
            .child(
                line()
                    .child(primary(p, "Start free with OpenRouter", State::start_free))
                    .child(open_ais(p, "I already have an AI")),
            )
            .child(note(
                p,
                "The text you rewrite goes to OpenRouter and the maker of the free model, who may keep it. Leave out passwords and secrets.",
            )),
    );
    if matches!(s.link(Kind::ChatGpt), Link::Failed(_)) {
        rest.push(
            line()
                .key("chatgpt")
                .child(crate::logos::logo(p, Kind::ChatGpt, 18.))
                .child(
                    note(
                        p,
                        "Already pay for ChatGPT? Use your plan, with no API key.",
                    )
                    .grow(1.)
                    .shrink(),
                )
                .child(button(p, "Sign in with ChatGPT", State::use_chatgpt)),
        )
    }
    // What's here already, one click away.
    for kind in s.found().into_iter().take(3) {
        let (words, act) = if s.signed_out(kind) {
            (
                format!("{} is on this computer, but signed out.", kind.name()),
                "Sign in…",
            )
        } else {
            (
                format!(
                    "{} is ready on this computer. {}.",
                    kind.name(),
                    kind.billing().words()
                ),
                "Use it",
            )
        };
        rest.push(
            line()
                .key(kind.id())
                .child(crate::logos::logo(p, kind, 18.))
                .child(note(p, words).grow(1.).shrink())
                .child(button(p, act, move |s: &mut State| s.add_ai(kind))),
        )
    }
    if checking(s) {
        rest.push(waiting(
            p,
            "Checking this computer for AIs you already have…",
        ))
    }
    card(
        p,
        "connect",
        "Connect a free AI",
        "WheelAI needs an AI to do the writing. You only do this once.",
        rest,
    )
}
fn test(s: &State, p: Paint) -> El {
    let Some(kind) = runs(s) else {
        return connect(s, p);
    };
    let name = kind.short();
    if let Some(Tested::Failed(e)) = s.tested(kind) {
        return card(
            p,
            "test-failed",
            &format!("{name} didn't answer"),
            format!("{}.", e.words.trim_end_matches('.')),
            vec![
                line()
                    .child(primary(p, "Try again", move |s: &mut State| {
                        s.test_ai(kind)
                    }))
                    .child(open_ais(p, "Choose another AI")),
            ],
        );
    }
    card(
        p,
        "test",
        &format!("Checking that {name} answers"),
        "WheelAI sends a short sentence of its own, none of your text.",
        vec![waiting(p, "This takes a few seconds…")],
    )
}
fn rewrite(s: &State, p: Paint) -> El {
    let (verb, keys) = crate::views::opener(s, false);
    let how = line()
        .gap(6.)
        .child(note(
            p,
            format!("Select the sample text below, then {verb}"),
        ))
        .children(crate::views::keys(p, keys.clone()));
    let mut rest = vec![how];
    if keys.is_none() {
        rest.push(line().child(button(p, "Open Shortcuts", |s: &mut State| {
            s.go(Tab::Shortcuts)
        })))
    }
    let answered = match runs(s).map(|k| (k, s.tested(k))) {
        Some((k, Some(Tested::Works(_)))) => format!("{} works. ", k.short()),
        _ => String::new(),
    };
    card(
        p,
        "rewrite",
        "Try your first rewrite",
        format!("{answered}Now do it yourself, just as you will in your other apps."),
        rest,
    )
}
fn all_set(s: &State, p: Paint) -> El {
    let (verb, keys) = crate::views::opener(s, true);
    let how = line()
        .gap(6.)
        .child(note(p, format!("In any app: select text, then {verb}")))
        .children(crate::views::keys(p, keys));
    let mut rest = vec![how];
    rest.push(note(p, crate::os::STAYS));
    rest.push(line().child(primary(p, "Done", State::finish_setup)));
    card(
        p,
        "done",
        "You're all set",
        "Not what you wanted? Press Undo right after a rewrite and your own words come back.",
        rest,
    )
}
/// Home while WheelAI is being set up.
pub fn page(s: &State, p: Paint, try_it: El) -> Page {
    let at = step(s);
    let (now, practise) = match at {
        Step::Welcome => (welcome(p), false),
        Step::Reach => (reach(s, p), false),
        Step::Connect => (connect(s, p), false),
        Step::Test => (test(s, p), false),
        Step::Rewrite => (rewrite(s, p), true),
        Step::Done => (all_set(s, p), true),
    };
    let leave = can_skip(s).then(|| {
        let (name, words) = if s.guide.again {
            ("Leave setup", "Your settings stay as they are.")
        } else {
            ("Skip", "Your AI works, so you can start using WheelAI now.")
        };
        let footer = row()
            .justify_between()
            .center_y()
            .child(note(p, words))
            .child(button(p, name, State::finish_setup));
        crate::welcome::tray_tip(p, footer)
    });
    Page::new()
        .child(hero(s, p, at))
        .child(now)
        .children(practise.then_some(try_it))
        .children(leave)
}
/// The setup at each step, for the previews.
pub fn preview(s: &mut State, at: Step) {
    let works = Tested::Works(Duration::from_millis(2100));
    s.guide.begun = at != Step::Welcome;
    let reached = !matches!(at, Step::Welcome | Step::Reach);
    (s.trusted, s.heard_shortcut) = (reached, reached);
    if matches!(at, Step::Test | Step::Rewrite | Step::Done) {
        s.settings.ais = vec![wheelai_core::Ai::new(FREE.id())];
        s.links[FREE.index()] = Link::Ready(ai::Account {
            label: "50 free uses left today".into(),
            models: vec![ai::Model {
                id: "a/b:free".into(),
                name: "Model (free)".into(),
                detail: "Free".into(),
                cost: 0,
                efforts: vec![],
            }],
            usage: None,
        });
        let tested = if at == Step::Test {
            Tested::Running
        } else {
            works
        };
        s.set_tested(FREE, Some(tested))
    }
    s.tried = at == Step::Done
}
/// On the AI page, the way back while WheelAI is being set up.
pub fn back(s: &State, p: Paint) -> Option<El> {
    s.setting_up().then(|| {
        let words = if s.route().is_ok() {
            "Your AI is connected. Go back to finish setting up."
        } else {
            "Connect one AI here, then go back to finish setting up."
        };
        group(
            p,
            "back",
            "",
            [item(
                p,
                "Setting up WheelAI",
                words,
                if s.route().is_ok() {
                    primary(p, "Back to setup", |s: &mut State| s.go(Tab::Home))
                } else {
                    button(p, "Back to setup", |s: &mut State| s.go(Tab::Home))
                },
            )],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_tests::ready;
    use crate::native_tests::scratch_state;

    fn someone_new() -> (State, tempfile::TempDir) {
        let (mut s, dir) = scratch_state();
        s.settings.onboarding_done = false;
        s.settings.ais.clear();
        (s.trusted, s.heard_shortcut) = (false, false);
        for kind in Kind::ALL {
            s.links[kind.index()] = Link::Failed(ai::Why::NoKey.say("Add your key"))
        }
        (s, dir)
    }
    fn reached(s: &mut State) {
        (s.trusted, s.heard_shortcut) = (true, true)
    }
    #[test]
    fn setup_goes_step_by_step_and_needs_an_ai_that_answers() {
        let (mut s, _dir) = someone_new();
        assert_eq!(step(&s), Step::Welcome);
        s.guide.begun = true;
        assert_eq!(step(&s), Step::Reach);
        reached(&mut s);
        assert_eq!(step(&s), Step::Connect);
        // Listed but signed out, or waiting for the browser, isn't connected.
        s.settings.ais = vec![wheelai_core::Ai::new(FREE.id())];
        s.links[FREE.index()] = Link::SigningIn;
        assert_eq!((step(&s), signing_in(&s)), (Step::Connect, Some(FREE)));
        s.links[FREE.index()] = Link::Failed(ai::Why::SignedOut.say("Sign in to OpenRouter"));
        assert_eq!(step(&s), Step::Connect);
        // Connected isn't enough either: it has to answer.
        s.links[FREE.index()] = ready("a/b:free", None);
        assert_eq!(step(&s), Step::Test);
        s.set_tested(FREE, Some(Tested::Running));
        assert_eq!(step(&s), Step::Test);
        s.set_tested(
            FREE,
            Some(Tested::Failed(ai::Why::Busy.say("OpenRouter is busy"))),
        );
        assert_eq!(step(&s), Step::Test);
        s.set_tested(FREE, Some(Tested::Works(Duration::from_secs(2))));
        assert_eq!(step(&s), Step::Rewrite);
        s.tried = true;
        assert_eq!(step(&s), Step::Done);
    }
    #[test]
    fn setup_picks_up_where_it_was_left() {
        // WheelAI was closed after allowing Accessibility: no welcome again, straight on.
        let (mut s, _dir) = someone_new();
        reached(&mut s);
        assert_eq!(step(&s), Step::Connect);
        assert!(s.setting_up());
    }
    #[test]
    fn only_the_first_rewrite_can_be_skipped() {
        let (mut s, _dir) = someone_new();
        let stuck = |s: &State, at: Step| step(s) == at && !can_skip(s) && s.needs_setup();
        assert!(stuck(&s, Step::Welcome));
        s.guide.begun = true;
        assert!(stuck(&s, Step::Reach));
        reached(&mut s);
        assert!(stuck(&s, Step::Connect));
        // An AI that's connected but hasn't answered doesn't open the way.
        s.settings.ais = vec![wheelai_core::Ai::new(FREE.id())];
        s.links[FREE.index()] = ready("a/b:free", None);
        assert!(stuck(&s, Step::Test));
        s.set_tested(FREE, Some(Tested::Failed(ai::Why::Busy.say("Busy"))));
        assert!(stuck(&s, Step::Test));
        s.set_tested(FREE, Some(Tested::Works(Duration::from_secs(2))));
        assert!(step(&s) == Step::Rewrite && can_skip(&s) && !s.needs_setup());
        // Going through it again without an AI is no way around it either.
        s.settings.onboarding_done = true;
        s.set_up_again();
        assert!(can_skip(&s));
        s.settings.ais.clear();
        assert!(!can_skip(&s));
    }
    #[test]
    fn going_through_it_again_keeps_everything() {
        let (mut s, _dir) = scratch_state();
        s.settings.onboarding_done = true;
        s.settings.ais = vec![wheelai_core::Ai::new(FREE.id())];
        s.links[FREE.index()] = ready("a/b:free", None);
        reached(&mut s);
        s.tried = true;
        let before = s.settings.clone();
        assert!(!s.setting_up());
        s.set_up_again();
        assert!(s.setting_up() && s.tab == Tab::Home);
        assert_eq!(step(&s), Step::Welcome);
        s.guide.begun = true;
        // Its AI is still there, and is tested afresh.
        assert_eq!(step(&s), Step::Test);
        s.finish_setup();
        assert!(!s.setting_up() && s.settings == before);
    }
}
