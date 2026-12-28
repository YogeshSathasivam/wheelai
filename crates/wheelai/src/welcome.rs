//! Pieces of the guided setup (`guide`) that belong to one system: Windows' shortcut check and tray
//! tip, and the way back when macOS stops trusting WheelAI.
use super::*;
use crate::ui::*;
use rune::{Color, El, Spring, SpringPair, Transition, col, el, icon, row, text};

/// macOS doesn't trust this build: Accessibility isn't on, or it was turned on for a build
/// signed differently. Windows has no Accessibility switch to guide to.
impl State {
    pub fn needs_access(&self) -> bool {
        cfg!(target_os = "macos") && !self.trusted
    }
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
/// Windows' first step, in place of Accessibility: pressing the wheel's shortcut once. What to say
/// about it, and what to press.
pub fn shortcut(s: &State, p: Paint) -> (&'static str, El) {
    let keys = crate::views::binding(s, "wheel");
    let clash = cjk()
        && s.settings
            .bindings
            .iter()
            .any(|b| b.action == "wheel" && b.enabled && b.key == "ctrl+space");
    let (words, action) = if keys.is_none() {
        (
            "The wheel has no shortcut. Give it one to open it from any app.",
            primary(p, "Open Shortcuts", |s: &mut State| s.go(Tab::Shortcuts)),
        )
    } else if clash {
        (
            "Ctrl+Space also switches your input method, so WheelAI should use another shortcut.",
            primary(p, "Use Ctrl+Shift+Space", State::avoid_input_switch),
        )
    } else {
        (
            "This shortcut opens WheelAI in any app. Press it once to check that WheelAI hears it.",
            primary(p, "Press it now", State::listen_for_shortcut),
        )
    };
    let action = line()
        .gap(10.)
        .children(crate::views::keys(p, keys))
        .child(action);
    (words, action)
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

/// After setup, the way back when macOS stops trusting WheelAI. For a build signed differently it
/// keeps the old entry in the list, switched on but not matching, which has to go first.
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

#[cfg(not(windows))]
pub fn tray_tip(_: Paint, footer: El) -> El {
    footer
}
/// Windows tucks new tray icons into the overflow, so the first run shows how to keep Orbit in
/// view.
#[cfg(windows)]
pub fn tray_tip(p: Paint, footer: El) -> El {
    col().gap(6.).child(footer).child(
        line()
            .gap(6.)
            .child(note(
                p,
                "Keep Orbit in view: Settings ▸ Personalization ▸ Taskbar ▸ Other system tray icons.",
            ))
            .child(link(
                p,
                "Show me",
                "Show taskbar settings".into(),
                |_, _| wheelai_platform::open_settings("ms-settings:taskbar"),
            )),
    )
}
