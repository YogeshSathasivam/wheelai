//! The main window: sidebar, toast and the Home, Settings and About pages.
use super::*;
use crate::ui::{self, *};
use rune::{Cx, El, Icon, ScrollSpec, col, el, icon, row, text, text_input, tok::motion};

pub fn paint(s: &State, cx: &Cx<State>) -> Paint {
    ui::paint(&s.settings.appearance, cx.system_dark())
}
const TABS: [(Tab, &str, &Icon); 4] = [
    (Tab::Home, "Home", &HOME),
    (Tab::Actions, "Actions", &GRID),
    (Tab::Settings, "Settings", &GEAR),
    (Tab::About, "About", &INFO),
];
const NAV_H: f32 = 30.;
const NAV_GAP: f32 = 2.;
const SIDE_W: f32 = 188.;

fn nav_item<M>(
    p: Paint,
    name: &'static str,
    i: &'static Icon,
    on: bool,
    f: impl rune::IntoPressHandler<M>,
) -> El {
    row()
        .key(name)
        .role("tab")
        .label(name)
        .checked(on)
        .focusable(true)
        .h(NAV_H)
        .px(9.)
        .gap(9.)
        .radius(7.)
        .center_y()
        .hover(p.faint)
        .on_press(f)
        .child(icon(i, 15.).color(if on { p.t.text } else { p.t.text_secondary }))
        .child(
            text(name)
                .font(if on { MEDIUM } else { BODY })
                .color(if on { p.t.text } else { p.t.text_secondary })
                .a11y_hidden(),
        )
}
fn nav(s: &State, p: Paint) -> El {
    let at = TABS.iter().position(|t| t.0 == s.tab).unwrap_or(0);
    let mut items = col().key("nav").role("tablist").gap(NAV_GAP).child(
        el().key("nav-indicator")
            .absolute(0., at as f32 * (NAV_H + NAV_GAP))
            .size(SIDE_W - 20., NAV_H)
            .radius(7.)
            .fill(p.t.control_track)
            .motion(ARRIVE)
            .a11y_hidden(),
    );
    for (tab, name, i) in TABS {
        items = items.child(nav_item(p, name, i, s.tab == tab, move |s: &mut State| {
            s.tab = tab;
            s.status.clear()
        }))
    }
    let brand = line()
        .gap(9.)
        .px(9.)
        .child(icon(&WHEEL, 17.).color(p.t.text))
        .child(text("WheelAI").font(MEDIUM).color(p.t.text));
    let pause = row()
        .key("pause")
        .role("button")
        .label(if s.paused { "Resume" } else { "Pause" })
        .focusable(true)
        .h(NAV_H)
        .px(9.)
        .gap(9.)
        .radius(7.)
        .center_y()
        .hover(p.faint)
        .on_press(State::toggle_pause)
        .child(
            el().size(7., 7.)
                .radius(3.5)
                .fill(if s.paused { p.warn } else { p.good })
                .mx(4.),
        )
        .child(
            text(if s.paused { "Paused" } else { "Active" })
                .font(BODY)
                .color(p.t.text_secondary)
                .grow(1.),
        )
        .child(
            text(if s.paused { "Resume" } else { "Pause" })
                .font(SMALL)
                .color(p.t.text_secondary),
        );
    col()
        .w(SIDE_W)
        .h_full()
        .px(10.)
        .pt(18.)
        .pb(12.)
        .gap(18.)
        .fill(p.side)
        .child(brand)
        .child(items)
        .child(el().grow(1.))
        .child(nav_item(p, "Shortcuts", &KEYBOARD, false, State::open_keys))
        .child(pause)
}
fn toast(s: &State, p: Paint) -> El {
    let bar = row().h(40.).w_full().center();
    if s.status.is_empty() {
        return bar;
    }
    bar.child(
        text(s.status.clone())
            .key(s.status.as_str())
            .role("status")
            .font(SMALL)
            .color(p.t.text_secondary)
            .max_w(440.)
            .truncate()
            .transition(rise()),
    )
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    #[cfg(debug_assertions)]
    if std::env::var("WHEELAI_PREVIEW").as_deref() == Ok("keys") {
        return shortcuts::view(s, cx);
    }
    let p = paint(s, cx);
    let (title, body) = match s.tab {
        Tab::Home => ("Home", home(s, p)),
        Tab::Actions => ("Actions", pages::actions(s, p)),
        Tab::Settings => ("Settings", settings(s, p)),
        Tab::About => ("About", about(p)),
    };
    let page = col()
        .key(format!("page-{}", s.tab as u8))
        .gap(24.)
        .px(32.)
        .pt(28.)
        .pb(8.)
        .transition(rise())
        .child(text(title).font(TITLE).color(p.t.text))
        .child(body);
    let content = col()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .child(
            col()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(page),
        )
        .child(toast(s, p));
    row()
        .w_full()
        .h_full()
        .fill(p.t.bg)
        .child(nav(s, p))
        .child(el().w(1.).h_full().fill(p.t.separator))
        .child(content)
}
fn binding(s: &State, action: &str) -> Vec<String> {
    s.settings
        .bindings
        .iter()
        .find(|b| b.action == action && b.enabled)
        .map(|b| shortcuts::caps(&b.key))
        .unwrap_or_else(|| vec!["Not set".into()])
}
fn codex_status(s: &State, p: Paint) -> El {
    let c = if s.health == "Ready" {
        p.good
    } else if s.health.starts_with("Checking") {
        p.t.text_secondary
    } else {
        p.warn
    };
    status(p, &s.health, c)
}
fn home(s: &State, p: Paint) -> El {
    let trusted = wheelai_platform::trusted();
    let access = if trusted {
        status(p, "Allowed", p.good)
    } else {
        button(p, "Allow…", |_: &mut State| {
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("/usr/bin/open")
                .arg(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                )
                .spawn();
        })
    };
    let scratch = text_input(&s.scratch, BODY.lh(20.))
        .key("scratch")
        .label("Try it")
        .color(p.t.text)
        .padding(14.)
        .min_h(92.)
        .radius(10.)
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .focus_border(p.accent)
        .on_edit(|s: &mut State| &mut s.scratch);
    let mut view = col()
        .gap(24.)
        .child(note(
            p,
            "Select text in any app, then use a shortcut. WheelAI rewrites it in place, and you can undo.",
        ))
        .child(group(
            p,
            "keys",
            "Shortcuts",
            [
                item(
                    p,
                    "Action wheel",
                    "",
                    keycaps(p, &binding(s, "wheel")),
                ),
                item(
                    p,
                    "Quick rephrase",
                    "",
                    keycaps(p, &binding(s, "rephrase")),
                ),
            ],
        ))
        .child(
            col()
                .gap(8.)
                .child(heading(p, "Try it here"))
                .child(scratch)
                .child(
                    row()
                        .justify_between()
                        .center_y()
                        .child(note(p, "Select part of this text and press a shortcut."))
                        .child(button(p, "Reset", |s: &mut State| {
                            s.cancel();
                            s.scratch = TextEdit::new(SAMPLE)
                        })),
                ),
        )
        .child(group(
            p,
            "status",
            "Status",
            [
                item(
                    p,
                    "Codex",
                    "Uses your own Codex CLI sign-in.",
                    line().child(codex_status(s, p)).child(tool(
                        p,
                        &REPHRASE,
                        "Check again",
                        State::health,
                    )),
                ),
                item(
                    p,
                    "Accessibility",
                    "Needed to read and replace selected text.",
                    access,
                ),
            ],
        ));
    if !s.settings.onboarding_done {
        view = view.child(
            row()
                .justify_between()
                .center_y()
                .child(note(p, "WheelAI keeps running in the menu bar."))
                .child(primary(p, "Done", |s: &mut State| {
                    s.change(|p| p.onboarding_done = true);
                    if s.settings.onboarding_done {
                        s.handle().hide()
                    }
                })),
        )
    }
    view
}
fn settings(s: &State, p: Paint) -> El {
    let ps = &s.settings;
    let theme = ["System", "Light", "Dark"];
    let at = theme.iter().position(|v| *v == ps.appearance).unwrap_or(0);
    let mut excluded = vec![
        row()
            .px(14.)
            .py(10.)
            .gap(8.)
            .center_y()
            .child(
                field(
                    p,
                    "Excluded app",
                    &s.exclusion,
                    "App name or bundle ID",
                    |s| &mut s.exclusion,
                )
                .grow(1.)
                .shrink(),
            )
            .child(button(p, "Add", |s: &mut State| {
                let name = s.exclusion.text.trim().to_string();
                if name.is_empty() {
                    return;
                }
                s.change(|p| {
                    if !p.excluded.contains(&name) {
                        p.excluded.push(name)
                    }
                });
                s.exclusion = TextEdit::new("")
            })),
    ];
    for (i, e) in ps.excluded.iter().enumerate() {
        excluded.push(
            item(
                p,
                e.clone(),
                "",
                tool(p, &CLOSE, "Remove", move |s: &mut State| {
                    s.change(|p| {
                        p.excluded.remove(i);
                    })
                }),
            )
            .key(e.as_str()),
        )
    }
    let language = row()
        .gap(8.)
        .center_y()
        .child(
            field(p, "Language", &s.language, "Ask each time", |s| {
                &mut s.language
            })
            .w(150.),
        )
        .child(button(p, "Save", |s: &mut State| {
            let l = s.language.text.trim().to_string();
            match ai::LANGUAGES.iter().find(|v| v.eq_ignore_ascii_case(&l)) {
                Some(v) => {
                    s.language = TextEdit::new(*v);
                    s.change(|p| p.language = (*v).into())
                }
                None if l.is_empty() => s.change(|p| p.language.clear()),
                None => s.status = "Choose a listed language, such as Spanish".into(),
            }
        }));
    col()
        .gap(24.)
        .child(group(
            p,
            "general",
            "General",
            [
                item(
                    p,
                    "Appearance",
                    "",
                    segmented(p, "theme", &theme, at, |s: &mut State, v| {
                        s.change(|p| p.appearance = v.into())
                    }),
                ),
                item(
                    p,
                    "Open at login",
                    "",
                    switch(p, "Open at login", ps.login, |s: &mut State| {
                        s.change(|p| p.login = !p.login)
                    }),
                ),
                item(
                    p,
                    "Show actions as a list",
                    "Instead of the wheel.",
                    switch(p, "Show actions as a list", ps.list, |s: &mut State| {
                        s.change(|p| p.list = !p.list)
                    }),
                ),
                item(
                    p,
                    "Floating button",
                    "Appears next to selected text.",
                    switch(p, "Floating button", ps.floating, |s: &mut State| {
                        s.change(|p| p.floating = !p.floating)
                    }),
                ),
            ],
        ))
        .child(group(
            p,
            "writing",
            "Writing",
            [
                item(
                    p,
                    "Translate into",
                    "Leave empty to choose each time.",
                    language,
                ),
                item(
                    p,
                    "Undo available for",
                    "",
                    stepper(
                        p,
                        format!("{} s", ps.undo_seconds),
                        |s: &mut State| s.change(|p| p.undo_seconds = (p.undo_seconds - 1).max(3)),
                        |s: &mut State| s.change(|p| p.undo_seconds = (p.undo_seconds + 1).min(30)),
                    ),
                ),
                item(
                    p,
                    "Keyboard shortcuts",
                    "",
                    button(p, "Customize…", State::open_keys),
                ),
            ],
        ))
        .child(group(p, "excluded", "Never use in", excluded))
        .child(group(
            p,
            "reset",
            "",
            [item(
                p,
                "Reset all settings",
                "Shortcuts, actions and preferences return to their defaults.",
                danger(p, "Reset…", |s: &mut State| {
                    if s.status == "Click Reset again to confirm" {
                        s.cancel();
                        s.change(|p| *p = Preferences::default());
                        s.language = TextEdit::new("")
                    } else {
                        s.status = "Click Reset again to confirm".into()
                    }
                }),
            )],
        ))
}
fn about(p: Paint) -> El {
    col()
        .gap(24.)
        .child(
            line()
                .gap(14.)
                .child(
                    icon(&WHEEL, 40.)
                        .color(p.t.text)
                        .hover_scale(1.08)
                        .motion(motion::POP),
                )
                .child(
                    col()
                        .gap(2.)
                        .child(text("WheelAI").font(MEDIUM).color(p.t.text))
                        .child(note(p, "Version 0.1.0 · Private build")),
                ),
        )
        .child(group(
            p,
            "privacy",
            "Privacy",
            [
                item(
                    p,
                    "Only what you select",
                    "Text is read when you use a shortcut and sent to Codex for that one rewrite.",
                    el(),
                ),
                item(
                    p,
                    "Nothing kept",
                    "No history, clipboard monitoring, keystroke logging or analytics.",
                    el(),
                ),
                item(
                    p,
                    "Locked-down Codex",
                    "Requests run without tools, web search, files or your Codex config.",
                    el(),
                ),
                item(p, "Password fields", "Never read.", el()),
            ],
        ))
        .child(group(
            p,
            "quit",
            "",
            [item(
                p,
                "Quit WheelAI",
                "Shortcuts stop working until you open it again.",
                button(p, "Quit", |s: &mut State| {
                    s.cancel();
                    s.handle().quit()
                }),
            )],
        ))
}
