//! The first run on Home: three steps with Orbit, each cheered as it's done.
//!
//! Allow Accessibility (on Windows, check the shortcut), connect an AI, then try a first rewrite
//! on the sample text. Each step reads live state, so a step done anywhere (System Settings, the
//! AI page, the overlay) ticks here too.
use super::*;
use crate::mascot::{Mood, orbit};
use crate::providers::Link;
use crate::ui::*;
use rune::{Color, El, Spring, SpringPair, Transition, col, el, icon, row, text};

/// How long Orbit cheers a step once it's done.
const CHEER: Duration = Duration::from_millis(3500);

/// Which of the three steps are done. Windows asks no permission, so its first step is hearing
/// the shortcut once; a rewrite already proves it.
fn done(s: &State) -> [bool; 3] {
    let first = if cfg!(windows) {
        s.heard_shortcut || s.tried
    } else {
        s.trusted
    };
    [first, s.route().is_ok(), s.tried]
}
fn count(s: &State) -> usize {
    done(s).iter().filter(|d| **d).count()
}

impl State {
    /// Notices a step done since the last tick, and when Orbit's cheer for it is over.
    pub fn track_first_run(&mut self) -> bool {
        if self.settings.onboarding_done {
            return false;
        }
        let n = count(self);
        match self.cheer {
            // What was already done at launch isn't news.
            (None, _) => {
                self.cheer = (Some(n), None);
                false
            }
            (Some(seen), _) if n > seen => {
                self.cheer = (Some(n), Some(Instant::now()));
                true
            }
            (Some(seen), at) if n < seen => {
                self.cheer = (Some(n), at);
                true
            }
            (Some(seen), Some(at)) if at.elapsed() >= CHEER => {
                self.cheer = (Some(seen), None);
                true
            }
            _ => false,
        }
    }
    /// macOS no longer trusts this build: after an update or a reinstall, since a new build has
    /// a new signature. Windows has no Accessibility switch to guide to.
    pub fn needs_access(&self) -> bool {
        cfg!(target_os = "macos") && !self.trusted
    }
    /// Ends the first run; Home then shows status instead, and the window steps aside. WheelAI
    /// opens at login from here on, unless that was switched off along the way.
    fn finish_first_run(&mut self) {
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
}

/// Orbit and a greeting that follows the steps, with a bar that fills as they're done.
pub fn hero(s: &State, p: Paint) -> El {
    let n = count(s);
    let cheering = s.cheer.1.is_some();
    let mood = if n == 3 || cheering {
        Mood::Happy
    } else if s.stage == workflow::Stage::Busy {
        Mood::Thinking
    } else if !s.trusted {
        Mood::Oops
    } else {
        Mood::Idle
    };
    let (title, detail) = match n {
        3 => (
            "You're all set".to_string(),
            "Select text in any app and use your shortcut. Orbit takes it from there.".to_string(),
        ),
        0 => (
            "Welcome to WheelAI".to_string(),
            "Three quick steps and Orbit is ready to rewrite with you.".to_string(),
        ),
        n => ("Welcome to WheelAI".to_string(), format!("{n} of 3 done.")),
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
        .child(el().grow((3 - n) as f32));
    row()
        .gap(18.)
        .center_y()
        .child(
            orbit(72., mood)
                .square()
                .boop(s.cheer.0.unwrap_or_default() as u32)
                .el()
                .a11y_hidden(),
        )
        .child(
            col()
                .gap(6.)
                .grow(1.)
                .shrink()
                .child(
                    text(title.clone())
                        .key(format!("hello-{title}"))
                        .transition(pop())
                        .font(HEADLINE)
                        .color(p.t.text),
                )
                .child(note(p, detail).key(format!("hello-{n}")).transition(pop()))
                .child(bar.mt(4.)),
        )
}

/// The three steps, the next one leading with the primary button.
pub fn steps(s: &State, p: Paint) -> El {
    let done = done(s);
    let next = done.iter().position(|d| !d);
    let ask = |n: usize, name: &str, f: fn(&mut State)| {
        if next == Some(n) {
            primary(p, name, f)
        } else {
            button(p, name, f)
        }
    };
    let checking = |s: &State| {
        !s.finding.is_empty()
            || s.listed()
                .into_iter()
                .any(|k| matches!(s.link(k), Link::Checking | Link::SigningIn))
    };
    let found = s.found().first().copied();
    let ai_detail = match s.route().ok().and_then(|r| r.into_iter().next()) {
        Some((kind, m)) => format!("Using {} with {}.", kind.name(), m.name),
        None if checking(s) => "Checking this computer for your AIs…".to_string(),
        None => match found {
            Some(kind) if s.signed_out(kind) => {
                format!("{} is on this computer. Sign in to use it.", kind.name())
            }
            Some(kind) => format!("{} is ready to use. It's charged per use.", kind.name()),
            None => {
                "Pick the one you like. Several are free, and OpenRouter's needs nothing installed."
                    .to_string()
            }
        },
    };
    let choose = |s: &mut State| s.go(Tab::Ai);
    let ai_action = line().gap(8.);
    let ai_action = if !done[1] && checking(s) {
        ai_action
            .child(spinner(p, 14.))
            .child(button(p, "Choose an AI…", choose))
    } else if let Some(kind) = found {
        let add = if s.signed_out(kind) {
            "Sign in…"
        } else {
            "Add"
        };
        ai_action
            .child(button(p, "Choose another…", choose))
            .child(ask(1, add, State::add_found))
    } else {
        ai_action
            .child(button(p, "Sign in free…", State::start_free))
            .child(ask(1, "Choose an AI…", choose))
    };
    let first = if cfg!(windows) {
        shortcut_step(s, p, done[0], next == Some(0))
    } else {
        (
            "Allow Accessibility",
            if done[0] {
                "WheelAI can read and replace the text you select.".to_string()
            } else if s.asked_access {
                // After an update the old entry stays switched on but no longer matches.
                "Already on in the list? Select WheelAI, click −, then click Allow… again."
                    .to_string()
            } else {
                "So WheelAI can read and replace the text you select.".to_string()
            },
            ask(0, "Allow…", State::ask_trust),
        )
    };
    let (verb, keys) = crate::views::opener(s, false);
    let rows = [
        first,
        ("Connect an AI", ai_detail, ai_action),
        (
            "Try your first rewrite",
            if done[2] {
                "Nice. Undo is in the capsule if you change your mind.".to_string()
            } else {
                format!("Select some of the sample below, then {verb}")
            },
            match keys {
                Some(k) => keycaps(p, &k),
                None => button(p, "Open Shortcuts", |s: &mut State| s.go(Tab::Shortcuts)),
            },
        ),
    ];
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (title, detail, action))| {
            let action = if done[i] && i < 2 {
                status(p, "Done", p.good)
            } else {
                action
            };
            step(p, i, done[i], next == Some(i), title, &detail, action)
        });
    group(p, "first-run", "Get started", rows)
}

/// Whether a Chinese, Japanese or Korean input method is installed, read once per launch.
#[cfg(windows)]
fn cjk() -> bool {
    static CJK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CJK.get_or_init(wheelai_platform::cjk_input)
}
#[cfg(not(windows))]
fn cjk() -> bool {
    false
}
impl State {
    /// The first run's way in for someone with no AI app: a free OpenRouter account, added
    /// first on the list so it runs actions straight away.
    fn start_free(&mut self) {
        use ai::Kind::OpenRouter;
        if !self.listed().contains(&OpenRouter) {
            self.change(|p| p.ais.insert(0, wheelai_core::Ai::new(OpenRouter.id())));
        }
        if !matches!(self.link(OpenRouter), Link::Ready(_) | Link::SigningIn) {
            self.sign_in(OpenRouter)
        }
    }
    /// Opens the shortcut tester, which says what it heard without running it. Hearing the
    /// shortcut there ticks the step.
    fn listen_for_shortcut(&mut self) {
        self.go(Tab::Shortcuts);
        self.start_test()
    }
    /// Moves the wheel off Ctrl+Space, which also switches Chinese, Japanese and Korean input.
    fn avoid_input_switch(&mut self) {
        self.change(|p| {
            for b in p
                .bindings
                .iter_mut()
                .filter(|b| b.action == "wheel" && b.key == "ctrl+space")
            {
                b.key = "ctrl+shift+space".into()
            }
        })
    }
}
/// Windows' first step, in place of Accessibility: pressing the wheel's shortcut once.
fn shortcut_step(s: &State, p: Paint, done: bool, next: bool) -> (&'static str, String, El) {
    let clash = !done
        && cjk()
        && s.settings
            .bindings
            .iter()
            .any(|b| b.action == "wheel" && b.enabled && b.key == "ctrl+space");
    let detail = if done {
        "WheelAI hears it in any app."
    } else if crate::views::binding(s, "wheel").is_none() {
        "The wheel has none. Give it one to open it from any app."
    } else if clash {
        "Ctrl+Space also switches your input method."
    } else {
        "Press it once to check that WheelAI hears it."
    };
    let ask = |name: &str, f: fn(&mut State)| {
        if next {
            primary(p, name, f)
        } else {
            button(p, name, f)
        }
    };
    let keys = crate::views::binding(s, "wheel");
    let action = if keys.is_none() {
        ask("Open Shortcuts", |s| s.go(Tab::Shortcuts))
    } else if clash {
        ask("Use Ctrl+Shift+Space", State::avoid_input_switch)
    } else {
        ask("Press it now", State::listen_for_shortcut)
    };
    (
        "Check your shortcut",
        detail.to_string(),
        line()
            .gap(10.)
            .children(crate::views::keys(p, keys))
            .child(action),
    )
}

/// One step: a number that turns into a tick when done, what it is, and how to do it.
fn step(p: Paint, i: usize, done: bool, next: bool, title: &str, detail: &str, action: El) -> El {
    let mark = el().size(26., 26.).radius(13.).center();
    let mark = if done {
        mark.key(format!("done-{i}"))
            .fill(p.good)
            .transition(
                Transition::scale(0.3)
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(Spring::new(0.45, 0.45), LEAVE)),
            )
            .child(icon(&CHECK, 15.).color(Color::WHITE))
    } else {
        mark.key(format!("todo-{i}"))
            .border(1.5, if next { p.accent } else { p.t.separator })
            .transition(pop())
            .child(text(format!("{}", i + 1)).font(LABEL).color(if next {
                p.t.text
            } else {
                p.t.text_secondary
            }))
    };
    row()
        .key(format!("step-{i}"))
        .min_h(60.)
        .px(14.)
        .py(10.)
        .gap(14.)
        .center_y()
        .opacity(if done || next { 1. } else { 0.6 })
        .child(mark.a11y_hidden())
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .label(format!(
                    "Step {} of 3: {title}{}",
                    i + 1,
                    if done { ", done" } else { "" }
                ))
                .child(label(p, title).a11y_hidden())
                .child(
                    note(p, detail)
                        .key(format!("detail-{i}-{done}"))
                        .transition(pop()),
                ),
        )
        .child(action)
}

/// After setup, the way back when macOS stops trusting WheelAI. macOS keeps the old entry in the
/// list, switched on, but it no longer matches, so it has to go before the new one works.
pub fn regrant(s: &State, p: Paint) -> El {
    let asked = s.asked_access;
    let (open, allow) = if asked {
        (
            button(p, "Open again", State::ask_trust),
            primary(p, "Allow…", State::ask_trust),
        )
    } else {
        (
            primary(p, "Open Settings", State::ask_trust),
            button(p, "Allow…", State::ask_trust),
        )
    };
    let rows = [
        (
            "Open Accessibility settings",
            "macOS asks again after WheelAI updates. Until then its shortcuts can't edit text.",
            open,
        ),
        (
            "Remove the old WheelAI",
            "Select WheelAI in the list and click −. That entry was for the previous version.",
            el(),
        ),
        (
            "Switch the new one on",
            "Click Allow… here, then turn WheelAI on in the list. This card goes by itself.",
            allow,
        ),
    ];
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (title, detail, action))| {
            let done = i == 0 && asked;
            step(p, i, done, (i == 0) != asked, title, detail, action)
        });
    group(p, "access-again", "Allow Accessibility again", rows)
}

/// What happens to WheelAI when the window closes, and the way out of the first run.
pub fn footer(s: &State, p: Paint) -> El {
    let all = count(s) == 3;
    let footer = row()
        .justify_between()
        .center_y()
        .child(note(p, crate::os::STAYS))
        .child(if all {
            primary(p, "Done", State::finish_first_run)
        } else {
            button(p, "Skip for now", State::finish_first_run)
        });
    tray_tip(p, footer)
}
#[cfg(not(windows))]
fn tray_tip(_: Paint, footer: El) -> El {
    footer
}
/// Windows tucks new tray icons into the overflow, so the first run shows how to keep Orbit in
/// view.
#[cfg(windows)]
fn tray_tip(p: Paint, footer: El) -> El {
    col().gap(6.).child(footer).child(
        line()
            .gap(6.)
            .child(note(
                p,
                "Keep Orbit in view: Settings ▸ Personalization ▸ Taskbar ▸ Other system tray icons.",
            ))
            .child(
                text("Show me")
                    .font(LABEL)
                    .color(p.accent_text)
                    .role("link")
                    .label("Show taskbar settings")
                    .focusable(true)
                    .press_scale(0.97)
                    .on_press(|_: &mut State, _: &mut rune::Tx| {
                        wheelai_platform::open_settings("ms-settings:taskbar")
                    }),
            ),
    )
}
