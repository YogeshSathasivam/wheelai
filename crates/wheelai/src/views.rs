//! The main window: sidebar, toast and the Home, Settings and About pages.
use super::*;
use crate::mascot::{Mood, orbit};
use crate::ui::{self, *};
use rune::{
    Cx, El, Icon, PopupItem, PopupMenu, ScrollSpec, Tx, col, el, icon, row, text, text_input,
    tok::motion,
};

pub fn paint(s: &State, cx: &Cx<State>) -> Paint {
    ui::paint(&s.settings.appearance, cx.system_dark())
}
const TABS: [(Tab, &str, &Icon); 5] = [
    (Tab::Home, "Home", &HOME),
    (Tab::Actions, "Actions", &GRID),
    (Tab::Ai, "AI", &SPARK),
    (Tab::Shortcuts, "Shortcuts", &KEYBOARD),
    (Tab::Settings, "Settings", &GEAR),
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
        .child(icon(i, 15.).color(if on { p.accent } else { p.t.text_secondary }))
        .child(
            text(name)
                .font(if on { MEDIUM } else { BODY })
                .color(if on { p.t.text } else { p.t.text_secondary })
                .a11y_hidden(),
        )
}
fn nav(s: &State, p: Paint, top: f32) -> El {
    let mut items = col().key("nav").role("tablist").gap(NAV_GAP);
    if let Some(at) = TABS.iter().position(|t| t.0 == s.tab) {
        items = items.child(
            el().key("nav-indicator")
                .absolute(0., at as f32 * (NAV_H + NAV_GAP))
                .size(SIDE_W - 20., NAV_H)
                .radius(7.)
                .fill(p.accent.alpha(if p.dark { 0.14 } else { 0.12 }))
                .motion(ARRIVE)
                .a11y_hidden(),
        )
    }
    for (tab, name, i) in TABS {
        items = items.child(nav_item(p, name, i, s.tab == tab, move |s: &mut State| {
            s.go(tab)
        }))
    }
    let about = s.tab == Tab::About;
    let about =
        nav_item(p, "About", &INFO, about, |s: &mut State| s.go(Tab::About)).fill(if about {
            p.accent.alpha(if p.dark { 0.14 } else { 0.12 })
        } else {
            rune::Color::TRANSPARENT
        });
    let brand = line()
        .gap(10.)
        .px(4.)
        .child(
            orbit(32., if s.paused { Mood::Sleepy } else { Mood::Idle })
                .square()
                .el()
                .a11y_hidden(),
        )
        .child(text("WheelAI").font(HEADLINE).color(p.t.text));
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
        .pt(top)
        .pb(12.)
        .gap(18.)
        .fill(p.side)
        .child(brand)
        .child(items)
        .child(el().grow(1.))
        .child(about)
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
    let p = paint(s, cx);
    // macOS draws the window buttons over the top of the sidebar; start below them.
    let top = if cx.titlebar_inset() > 0. { 46. } else { 18. };
    let (title, body) = match s.tab {
        Tab::Home => ("Home", home(s, p)),
        Tab::Actions => ("Actions", pages::actions(s, p)),
        Tab::Ai => ("AI", providers::page(s, p)),
        Tab::Shortcuts => ("Shortcuts", shortcuts::page(s, p)),
        Tab::Settings => ("Settings", settings(s, p)),
        Tab::About => ("About", about(s, p)),
    };
    let page = col()
        .key(format!("page-{}", s.tab as u8))
        .gap(24.)
        .px(32.)
        .pt(top - 4.)
        .pb(8.)
        .transition(rise())
        .child(text(title).font(TITLE).color(p.t.text))
        .child(body);
    // Recording or testing a shortcut takes the whole page and shows its own status.
    let session = (s.tab == Tab::Shortcuts)
        .then(|| shortcuts::session(s, p))
        .flatten();
    let content = col().grow(1.).min_w(0.).h_full();
    let content = match session {
        Some(card) => content.child(card.grow(1.)),
        None => content
            .child(
                col()
                    .grow(1.)
                    .min_h(0.)
                    .scroll(ScrollSpec::default())
                    .child(page),
            )
            .child(toast(s, p)),
    };
    row()
        .w_full()
        .h_full()
        .fill(p.t.bg)
        .child(nav(s, p, top))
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
/// Orbit on Home shows how WheelAI is doing: what it is working on, or what needs you.
fn orbit_mood(s: &State) -> Mood {
    match s.stage {
        workflow::Stage::Busy => Mood::Thinking,
        workflow::Stage::Done => Mood::Happy,
        workflow::Stage::Note => Mood::Oops,
        _ if s.paused => Mood::Sleepy,
        _ if !s.trusted => Mood::Oops,
        _ => Mood::Idle,
    }
}
fn home(s: &State, p: Paint) -> El {
    let trusted = s.trusted;
    let access = if trusted {
        status(p, "Allowed", p.good)
    } else {
        button(p, "Allow…", |_: &mut State| {
            // Registers this exact build and shows macOS's own prompt, then the list itself.
            if !wheelai_platform::request_trust() {
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg(
                        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                    )
                    .spawn();
            }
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
    let mut view = col().gap(24.);
    if let update::Update::Ready(v) = &s.update {
        view = view.child(group(
            p,
            "update",
            "",
            [item(
                p,
                format!("WheelAI {v} is ready"),
                "Restart WheelAI to start using it.",
                primary(p, "Restart", State::restart),
            )],
        ))
    }
    let mut view = view
        .child(
            line()
                .gap(16.)
                .child(orbit(56., orbit_mood(s)).square().el().a11y_hidden())
                .child(
                    note(
                        p,
                        "Select text in any app, then use a shortcut. WheelAI rewrites it in place, and you can undo.",
                    )
                    .grow(1.)
                    .shrink(),
                ),
        )
        .child(
            col()
                .gap(8.)
                .child(heading(p, "Try it here"))
                .child(scratch)
                .child(
                    row()
                        .justify_between()
                        .center_y()
                        .child(
                            line()
                                .gap(6.)
                                .child(note(p, "Select some of it, then press"))
                                .child(keycaps(p, &binding(s, "wheel")))
                                .child(note(p, "or"))
                                .child(keycaps(p, &binding(s, "rephrase"))),
                        )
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
                item(p, "AI", "Rewrites the text you select.", providers::summary(s, p)),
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
    let current = if s.settings.language.is_empty() {
        "Ask each time".to_string()
    } else {
        s.settings.language.clone()
    };
    let language = row()
        .key("language")
        .role("button")
        .label(format!("Translate into: {current}"))
        .focusable(true)
        .h(28.)
        .pl(10.)
        .pr(8.)
        .gap(6.)
        .radius(7.)
        .center_y()
        .hover_fill(p.t.control_track)
        .press_scale(0.97)
        .on_press(|s: &mut State, tx: &mut Tx| s.pick_language(tx))
        .child(text(current).font(MEDIUM).color(p.t.text).a11y_hidden())
        .child(icon(&CHEVRON, 12.).color(p.t.text_secondary));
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
                login::item_view(s, p),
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
                    if s.settings.language.is_empty() {
                        "Translate asks, starting with your last language."
                    } else {
                        "Translate always uses this language."
                    },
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
            ],
        ))
        .child(group(p, "excluded", "Never use in", excluded))
        .child(updates(s, p))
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
                    } else {
                        s.status = "Click Reset again to confirm".into()
                    }
                }),
            )],
        ))
}
fn updates(s: &State, p: Paint) -> El {
    let action = match &s.update {
        update::Update::Unsupported => el(),
        update::Update::Ready(_) => primary(p, "Restart", State::restart),
        update::Update::Checking => button(p, "Checking…", |_: &mut State| {}),
        _ => button(p, "Check now", |s: &mut State| s.check_update(true)),
    };
    let mut rows = vec![item(
        p,
        format!("WheelAI {}", update::VERSION),
        &s.update_note(),
        action,
    )];
    if s.update != update::Update::Unsupported {
        rows.push(item(
            p,
            "Install updates automatically",
            "Downloads new releases from GitHub. They start the next time WheelAI opens.",
            switch(
                p,
                "Install updates automatically",
                s.settings.auto_update,
                |s: &mut State| s.change(|p| p.auto_update = !p.auto_update),
            ),
        ))
    }
    group(p, "updates", "Updates", rows)
}
fn about(s: &State, p: Paint) -> El {
    let mood = if s.boops > 0 { Mood::Happy } else { Mood::Idle };
    col()
        .gap(24.)
        .child(
            line()
                .gap(18.)
                .child(
                    orbit(88., mood)
                        .square()
                        .boop(s.boops)
                        .el()
                        .role("button")
                        .label("Orbit, the WheelAI mascot")
                        .focusable(true)
                        .hover_scale(1.05)
                        .press_scale(0.94)
                        .motion(motion::POP)
                        .on_press(|s: &mut State| s.boops += 1),
                )
                .child(
                    col()
                        .gap(3.)
                        .child(text("WheelAI").font(HEADLINE).color(p.t.text))
                        .child(note(
                            p,
                            format!(
                                "Version {} · {}",
                                update::VERSION,
                                if update::RELEASED {
                                    "Open source, MIT License"
                                } else {
                                    "Development build"
                                }
                            ),
                        )),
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
                    "Text is read when you use a shortcut and sent to your chosen AI for that one rewrite.",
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
                    "Locked-down AI",
                    "Codex and Copilot run without tools, web search or access to your files.",
                    el(),
                ),
                item(p, "Password fields", "Never read.", el()),
                item(
                    p,
                    "Update checks",
                    "Ask GitHub for the latest release. Nothing about you or your text is sent.",
                    el(),
                ),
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

impl State {
    /// The default translation language: ask each time, or always one language.
    fn pick_language(&mut self, tx: &mut Tx) {
        let current = self.settings.language.clone();
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("ask", "Ask each time").checked(current.is_empty()))
            .separator();
        for (name, _) in wheelai_core::LANGUAGES {
            menu = menu.item(PopupItem::new(*name, *name).checked(*name == current))
        }
        tx.popup_menu(menu, "language", |s: &mut State, picked, _| {
            if let Some(lang) = picked {
                let lang = if lang == "ask" { "" } else { lang }.to_string();
                s.change(|p| p.language = lang)
            }
        });
    }
}
