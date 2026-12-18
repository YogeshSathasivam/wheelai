//! The preferences window: sidebar, page header, toast and the general pages.
use super::*;
use crate::ui::{self, *};
use rune::{
    Cx, El, Icon, ScrollSpec, col, el, icon, row, text, text_input,
    tok::{motion, type_},
};

pub fn paint(s: &State, cx: &Cx<State>) -> Paint {
    ui::paint(&s.settings.appearance, cx.system_dark())
}
const TABS: [(Tab, &str, &Icon); 6] = [
    (Tab::Start, "Get started", &SPARK),
    (Tab::General, "General", &SLIDERS),
    (Tab::Actions, "Actions", &GRID),
    (Tab::Connection, "AI connection", &PLUG),
    (Tab::Privacy, "Privacy", &SHIELD),
    (Tab::About, "About", &INFO),
];
const NAV_H: f32 = 32.;
const NAV_GAP: f32 = 2.;
const SIDE_W: f32 = 212.;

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
        .px(10.)
        .gap(10.)
        .radius(8.)
        .center_y()
        .hover(p.t.hover)
        .press_scale(0.98)
        .on_press(f)
        .child(icon(i, 16.).color(if on { p.accent } else { p.t.text_secondary }))
        .child(
            text(name)
                .font(if on { STRONG } else { type_::BODY })
                .color(if on { p.t.text } else { p.t.text_secondary })
                .a11y_hidden(),
        )
}
fn nav(s: &State, p: Paint) -> El {
    let at = TABS.iter().position(|t| t.0 == s.tab).unwrap_or(0);
    let mut items = col()
        .key("nav")
        .role("tablist")
        .gap(NAV_GAP)
        .motion(motion::SNAP)
        .child(
            el().key("nav-indicator")
                .absolute(0., at as f32 * (NAV_H + NAV_GAP))
                .size(SIDE_W - 24., NAV_H)
                .radius(8.)
                .fill(p.soft)
                .lead(motion::LEAD, motion::POP)
                .a11y_hidden(),
        );
    for (tab, name, i) in TABS {
        items = items.child(nav_item(p, name, i, s.tab == tab, move |s: &mut State| {
            if s.demo {
                s.cancel()
            }
            s.tab = tab;
            s.status.clear()
        }))
    }
    let brand = line().gap(10.).px(4.).child(logo(p, 30.)).child(
        col().gap(1.).child(strong(p, "WheelAI")).child(
            text("Writing tools on a wheel")
                .font(CAPTION)
                .color(p.t.text_secondary),
        ),
    );
    let state = if s.paused {
        chip(p, "Paused", p.warn)
    } else {
        chip(p, "Active", p.good)
    };
    let footer = col()
        .gap(8.)
        .child(nav_item(
            p,
            "Keyboard Shortcuts",
            &KEYBOARD,
            false,
            State::open_keys,
        ))
        .child(
            row()
                .px(6.)
                .center_y()
                .justify_between()
                .child(state)
                .child(if s.paused {
                    tool(p, &PLAY, "Resume WheelAI", State::toggle_pause)
                } else {
                    tool(p, &PAUSE, "Pause WheelAI", State::toggle_pause)
                }),
        );
    col()
        .w(SIDE_W)
        .h_full()
        .px(12.)
        .pt(20.)
        .pb(14.)
        .gap(22.)
        .fill(p.side)
        .child(brand)
        .child(items)
        .child(el().grow(1.))
        .child(footer)
}
fn header(tab: Tab) -> (&'static str, &'static str) {
    match tab {
        Tab::Start => (
            "Welcome to WheelAI",
            "Rewrite selected text from any shortcut. Try it safely on the sample below.",
        ),
        Tab::General => ("General", "Appearance, timing and how the wheel behaves."),
        Tab::Actions => (
            "Actions",
            "Choose what sits on each of the wheel's eight positions.",
        ),
        Tab::Connection => (
            "AI connection",
            "WheelAI uses your own Codex CLI sign-in and plan.",
        ),
        Tab::Privacy => ("Privacy", "What WheelAI can see, and the apps it ignores."),
        Tab::About => ("About", "Version, build and support."),
    }
}
fn toast(s: &State, p: Paint) -> El {
    let bar = row().h(46.).w_full().center();
    if s.status.is_empty() {
        return bar;
    }
    let ok = matches!(s.status.as_str(), "Saved" | "Restored");
    bar.child(
        row()
            .key(s.status.as_str())
            .role("status")
            .h(30.)
            .px(12.)
            .gap(8.)
            .radius(15.)
            .center_y()
            .fill(p.t.card)
            .border(1., p.t.card_border)
            .shadow(4., 14., p.t.shadow_soft)
            .transition(rise())
            .child(icon(if ok { &CHECK } else { &INFO }, 14.).color(if ok {
                p.good
            } else {
                p.accent
            }))
            .child(
                text(s.status.clone())
                    .font(type_::LABEL)
                    .color(p.t.text)
                    .max_w(420.)
                    .truncate(),
            ),
    )
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    #[cfg(debug_assertions)]
    if std::env::var("WHEELAI_PREVIEW").as_deref() == Ok("keys") {
        return shortcuts::view(s, cx);
    }
    let p = paint(s, cx);
    let body = match s.tab {
        Tab::Start => welcome(s, p),
        Tab::General => general(s, p),
        Tab::Actions => pages::actions(s, p),
        Tab::Connection => connection(s, p),
        Tab::Privacy => pages::privacy(s, p),
        Tab::About => about(p),
    };
    let (title, sub) = header(s.tab);
    let page = col()
        .key(format!("page-{}", s.tab as u8))
        .gap(22.)
        .px(28.)
        .pt(26.)
        .pb(12.)
        .transition(rise())
        .child(
            col()
                .gap(4.)
                .child(text(title).font(HEADING).color(p.t.text))
                .child(note(p, sub)),
        )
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
pub fn health_chip(s: &State, p: Paint) -> El {
    let c = if s.health.contains("signed in") {
        p.good
    } else if s.health.starts_with("Checking") {
        p.t.text_secondary
    } else {
        p.warn
    };
    chip(p, &s.health, c)
}
pub fn access_chip(p: Paint) -> El {
    if wheelai_platform::trusted() {
        chip(p, "Allowed", p.good)
    } else {
        chip(p, "Required", p.warn)
    }
}
fn binding(s: &State, action: &str) -> Vec<String> {
    s.settings
        .bindings
        .iter()
        .find(|b| b.action == action && b.enabled)
        .map(|b| shortcuts::caps(&b.key))
        .unwrap_or_else(|| vec!["Not set".into()])
}
fn heading(p: Paint, s: &str) -> El {
    text(s.to_uppercase())
        .font(type_::SECTION.tracking(0.4))
        .color(p.t.text_secondary)
        .ml(4.)
}
fn welcome(s: &State, p: Paint) -> El {
    let practice = text_input(&s.practice, type_::BODY.lh(20.))
        .key("practice")
        .label("Practice draft")
        .color(p.t.text)
        .padding(14.)
        .min_h(96.)
        .radius(10.)
        .fill(p.t.control_track)
        .border(1., p.t.card_border)
        .focus_border(p.accent)
        .on_edit(|s: &mut State| &mut s.practice);
    let run = if s.job.is_some() {
        line()
            .child(spinner(p, 16.))
            .child(note(p, "Codex is rewriting…"))
            .child(button(p, "Cancel", State::cancel))
    } else if s.undo_demo.is_some() {
        line()
            .child(icon(&CHECK, 16.).color(p.good))
            .child(note(p, "Rewritten"))
            .child(primary(p, "Undo", State::restore))
    } else {
        line().child(primary(p, "Rewrite sample", State::sample))
    };
    let tools = row()
        .gap(8.)
        .center_y()
        .child(run.key("run").transition(pop()))
        .child(el().grow(1.))
        .child(button(
            p,
            "Select all",
            |s: &mut State, tx: &mut rune::Tx| {
                tx.focus("practice", true);
                s.practice.set_selection(0, s.practice.text.len())
            },
        ))
        .child(button(p, "Reset", |s: &mut State| {
            s.cancel();
            s.practice = TextEdit::new(ai::SAMPLE)
        }))
        .child(button(p, "Open wheel", |s: &mut State| {
            if s.job.is_none() && !s.paused {
                s.cancel();
                s.demo = true;
                s.wheel()
            }
        }));
    let editor = col()
        .key("try")
        .gap(12.)
        .padding(14.)
        .radius(12.)
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .shadow(1., 2., p.t.shadow_soft)
        .child(practice)
        .child(tools);
    let notice = line()
        .px(4.)
        .child(icon(&INFO, 13.).color(p.t.text_secondary))
        .child(note(
            p,
            "Only this fixed sample is sent to Codex while drafts stay disabled.",
        ));
    let mut view = col()
        .gap(22.)
        .child(
            col()
                .gap(8.)
                .child(heading(p, "Try it"))
                .child(editor)
                .child(notice),
        )
        .child(section(
            p,
            "how",
            "Shortcuts",
            [
                icon_item(
                    p,
                    &REPHRASE,
                    "Quick Rephrase",
                    "Select text, then double-tap.",
                    keycaps(p, &binding(s, "rephrase")),
                ),
                icon_item(
                    p,
                    &WHEEL,
                    "Action wheel",
                    "Pick any of eight actions.",
                    keycaps(p, &binding(s, "wheel")),
                ),
            ],
        ))
        .child(section(
            p,
            "status",
            "Setup",
            [
                icon_item(
                    p,
                    &PLUG,
                    "Codex CLI",
                    "Signed in with your own account.",
                    health_chip(s, p),
                ),
                icon_item(
                    p,
                    &SHIELD,
                    "Accessibility",
                    "Lets WheelAI read and replace the selection.",
                    access_chip(p),
                ),
            ],
        ));
    if !s.settings.onboarding_done {
        view = view.child(
            row()
                .justify_between()
                .center_y()
                .child(note(p, "Shortcuts work everywhere once setup is finished."))
                .child(primary(p, "Finish setup", |s: &mut State| {
                    s.change(|p| p.onboarding_done = true);
                    if s.settings.onboarding_done {
                        s.tab = Tab::General;
                        s.handle().hide()
                    }
                })),
        )
    }
    view
}
fn language_chips(s: &State, p: Paint) -> El {
    let query = s.language.text.trim().to_lowercase();
    let mut chips = row().gap(6.).flex_wrap();
    for l in ai::LANGUAGES
        .iter()
        .copied()
        .filter(|v| v.to_lowercase().contains(&query))
        .take(8)
    {
        let on = s.settings.language == l;
        chips = chips.child(
            row()
                .key(l)
                .role("button")
                .label(l)
                .focusable(true)
                .h(26.)
                .px(10.)
                .radius(13.)
                .center()
                .fill(if on { p.soft } else { p.t.control_track })
                .hover_fill(if on { p.soft } else { p.t.control_off })
                .press_scale(0.95)
                .on_press(move |s: &mut State| {
                    s.language = TextEdit::new(l);
                    s.change(|p| p.language = l.into())
                })
                .child(
                    text(l)
                        .font(type_::LABEL)
                        .color(if on { p.accent } else { p.t.text })
                        .a11y_hidden(),
                ),
        )
    }
    chips
}
fn general(s: &State, p: Paint) -> El {
    let ps = &s.settings;
    let theme = ["System", "Light", "Dark"];
    let at = theme.iter().position(|v| *v == ps.appearance).unwrap_or(0);
    let language = row()
        .gap(8.)
        .center_y()
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, "Default language"))
                .child(note(
                    p,
                    if ps.language.is_empty() {
                        "Translate asks every time."
                    } else {
                        "Translate uses this language."
                    },
                )),
        )
        .child(
            field(p, "Language", &s.language, "Ask every time", |s| {
                &mut s.language
            })
            .w(160.),
        )
        .child(button(p, "Save", |s: &mut State| {
            let l = s.language.text.trim().to_string();
            if l.is_empty() || ai::LANGUAGES.iter().any(|v| v.eq_ignore_ascii_case(&l)) {
                s.change(|p| p.language = l)
            } else {
                s.status = "Choose a listed language".into()
            }
        }));
    col()
        .gap(22.)
        .child(section(
            p,
            "look",
            "Appearance",
            [item(
                p,
                "Theme",
                "Match macOS or choose a fixed look.",
                segmented(p, "theme", &theme, at, |s: &mut State, v| {
                    s.change(|p| p.appearance = v.into())
                }),
            )],
        ))
        .child(section(
            p,
            "behaviour",
            "Behaviour",
            [
                item(
                    p,
                    "Launch at login",
                    "Start quietly in the menu bar.",
                    switch(p, "Launch at login", ps.login, |s: &mut State| {
                        s.change(|p| p.login = !p.login)
                    }),
                ),
                item(
                    p,
                    "Accessible list",
                    "Show actions as a list instead of a wheel.",
                    switch(p, "Accessible list", ps.list, |s: &mut State| {
                        s.change(|p| p.list = !p.list)
                    }),
                ),
                item(
                    p,
                    "Floating button",
                    "Offer the wheel next to a selection in TextEdit.",
                    switch(p, "Floating button", ps.floating, |s: &mut State| {
                        s.change(|p| p.floating = !p.floating)
                    }),
                ),
                item(
                    p,
                    "Selection delay",
                    "Wait before showing the floating button.",
                    stepper(
                        p,
                        format!("{} ms", ps.delay_ms),
                        |s: &mut State| s.change(|p| p.delay_ms = (p.delay_ms - 50).max(100)),
                        |s: &mut State| s.change(|p| p.delay_ms = (p.delay_ms + 50).min(2000)),
                    ),
                ),
                item(
                    p,
                    "Undo window",
                    "How long Undo stays available.",
                    stepper(
                        p,
                        format!("{} s", ps.undo_seconds),
                        |s: &mut State| s.change(|p| p.undo_seconds = (p.undo_seconds - 1).max(3)),
                        |s: &mut State| s.change(|p| p.undo_seconds = (p.undo_seconds + 1).min(30)),
                    ),
                ),
            ],
        ))
        .child(section(
            p,
            "translate",
            "Translation",
            [col()
                .px(14.)
                .py(12.)
                .gap(12.)
                .child(language)
                .child(language_chips(s, p))],
        ))
}
fn connection(s: &State, p: Paint) -> El {
    let test = if s.job.is_some() {
        line()
            .child(spinner(p, 16.))
            .child(button(p, "Cancel", State::cancel))
    } else {
        line().child(primary(p, "Test with sample", |s: &mut State| {
            s.tab = Tab::Start;
            s.sample()
        }))
    };
    col()
        .gap(22.)
        .child(section(
            p,
            "codex",
            "Codex CLI",
            [
                icon_item(
                    p,
                    &PLUG,
                    "Status",
                    "Signed executable, pinned version.",
                    health_chip(s, p),
                ),
                item(
                    p,
                    "Sign in",
                    "Use the official Codex CLI. WheelAI stores no credentials.",
                    button(p, "Check again", State::health),
                ),
                item(
                    p,
                    "Test",
                    "Sends the fixed sample and may use your quota.",
                    test,
                ),
            ],
        ))
        .child(section(
            p,
            "isolation",
            "Isolation",
            [
                icon_item(
                    p,
                    &SHIELD,
                    "Read-only sandbox",
                    "No shell, apps, plugins, web search or project files.",
                    el(),
                ),
                icon_item(
                    p,
                    &CHECK,
                    "Strict replies",
                    "Unexpected events or extra commentary are rejected.",
                    el(),
                ),
                icon_item(p, &ALERT, "Drafts disabled", ai::BLOCKED, el()),
            ],
        ))
}
fn about(p: Paint) -> El {
    let hero = line().gap(16.).child(logo(p, 56.).hover_scale(1.06)).child(
        col()
            .gap(4.)
            .child(text("WheelAI 0.1.0").font(HEADING).color(p.t.text))
            .child(note(p, "Private development build · Rune and Rust"))
            .child(row().child(chip(p, "macOS", p.accent))),
    );
    col().gap(22.).child(hero).child(section(
        p,
        "notes",
        "",
        [
            icon_item(
                p,
                &SHIELD,
                "Updates",
                "No automatic updates. Install only verified builds.",
                el(),
            ),
            icon_item(
                p,
                &INFO,
                "Help",
                "See the local README and compatibility guide.",
                el(),
            ),
            item(
                p,
                "Quit WheelAI",
                "Shortcuts stop until you open it again.",
                danger(p, "Quit", |s: &mut State| {
                    s.cancel();
                    s.handle().quit()
                }),
            ),
        ],
    ))
}
