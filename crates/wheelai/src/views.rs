//! The main window: sidebar, toast and the Home, Settings and About pages.
use super::*;
use crate::mascot::{Mood, orbit};
use crate::ui::{self, *};
use rune::{
    Cx, El, Icon, ScrollSpec, SpringPair, Transition, col, el, icon, row, text, text_input,
    tok::motion,
};

pub fn paint(s: &State, cx: &Cx<State>) -> Paint {
    ui::paint(&s.settings.appearance, cx.system_dark())
}
/// Each page, with its icon and the filled one it shows while chosen.
type Icons = (&'static Icon, &'static Icon);
const TABS: [(Tab, &str, Icons); 5] = [
    (Tab::Home, "Home", (&HOME, &HOME_ON)),
    (Tab::Actions, "Actions", (&GRID, &GRID_ON)),
    (Tab::Ai, "AI", (&SPARK, &SPARK_ON)),
    (Tab::Shortcuts, "Shortcuts", (&KEYBOARD, &KEYBOARD_ON)),
    (Tab::Settings, "Settings", (&GEAR, &GEAR_ON)),
];
const NAV_H: f32 = 36.;
const NAV_GAP: f32 = 3.;
const SIDE_W: f32 = 232.;
/// The sidebar's inset from its edges.
const SIDE_PAD: f32 = 12.;

fn nav_item<M>(
    p: Paint,
    name: &'static str,
    i: Icons,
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
        .px(11.)
        .gap(11.)
        .radius(8.)
        .center_y()
        .hover(p.faint)
        .press_scale(0.98)
        .on_press(f)
        .child(
            // Remounts when chosen, so the icon springs up as the highlight slides to it.
            icon(if on { i.1 } else { i.0 }, 18.)
                .key(if on { "on" } else { "off" })
                .transition(
                    Transition::scale(0.55)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(rune::Spring::new(0.4, 0.42), LEAVE)),
                )
                .color(if on { p.accent } else { p.t.text_secondary }),
        )
        .child(
            text(name)
                .font(if on { NAV_ON } else { NAV })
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
                .size(SIDE_W - 2. * SIDE_PAD, NAV_H)
                .radius(8.)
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
    let about = nav_item(p, "About", (&INFO, &INFO_ON), about, |s: &mut State| {
        s.go(Tab::About)
    })
    .fill(if about {
        p.accent.alpha(if p.dark { 0.14 } else { 0.12 })
    } else {
        rune::Color::TRANSPARENT
    });
    let brand = line()
        .gap(12.)
        .px(4.)
        .child(
            orbit(40., if s.paused { Mood::Sleepy } else { Mood::Idle })
                .square()
                .el()
                .a11y_hidden(),
        )
        .child(text("WheelAI").font(HEADLINE).color(p.t.text));
    // Whether WheelAI is listening, and one icon to pause or resume it, named by its tooltip.
    let (glyph, tip) = if s.paused {
        (&PLAY, "Resume WheelAI")
    } else {
        (&PAUSE, "Pause WheelAI: shortcuts stop until you resume")
    };
    let pause = row()
        .key("pause")
        .h(NAV_H)
        .pl(11.)
        .pr(5.)
        .gap(11.)
        .center_y()
        .child(
            el().size(8., 8.)
                .radius(4.)
                .fill(if s.paused { p.warn } else { p.good })
                .mx(5.),
        )
        .child(
            text(if s.paused { "Paused" } else { "Active" })
                .font(NAV)
                .color(p.t.text_secondary)
                .grow(1.),
        )
        .child(
            tool(p, glyph, tip, State::toggle_pause)
                .key(if s.paused { "resume" } else { "pause" })
                .label(if s.paused { "Resume" } else { "Pause" })
                .transition(pop()),
        );
    col()
        .w(SIDE_W)
        .h_full()
        .px(SIDE_PAD)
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
    // Every section is keyed by the page and the window's visit, so switching page or bringing
    // the window forward plays the cascade: the title, then each section a beat after it.
    let visit = format!("{}-{}", s.tab as u8, s.visits);
    let enter = arrive(s.forward);
    let mut page = col().gap(24.).px(32.).pt(top - 4.).pb(8.).child(
        text(title)
            .font(TITLE)
            .color(p.t.text)
            .key(format!("title-{visit}"))
            .transition(enter),
    );
    for (i, section) in body.0.into_iter().enumerate() {
        page = page.child(
            col()
                .key(format!("section-{visit}-{i}"))
                .transition(enter)
                .enter_delay(cascade(i))
                .child(section),
        )
    }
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
pub fn binding(s: &State, action: &str) -> Vec<String> {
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
        workflow::Stage::Note | workflow::Stage::Fix => Mood::Oops,
        _ if s.paused => Mood::Sleepy,
        _ if !s.trusted => Mood::Oops,
        _ => Mood::Idle,
    }
}
fn home(s: &State, p: Paint) -> Page {
    let trusted = s.trusted;
    let access = if trusted {
        status(p, "Allowed", p.good)
    } else {
        button(p, "Allow…", State::ask_trust)
    };
    // A missing or signed-out AI gets the way to fix it, as the overlay's messages do.
    let ai = if providers::stuck(s) {
        line()
            .gap(10.)
            .child(providers::summary(s, p))
            .child(button(p, "Open AI settings", |s: &mut State| s.go(Tab::Ai)))
    } else {
        providers::summary(s, p)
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
    let mut view = Page::new();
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
    let try_it = col()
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
        );
    // The first run walks through setup; after it, Home shows how WheelAI is doing.
    if !s.settings.onboarding_done {
        return view
            .child(welcome::hero(s, p))
            .child(welcome::steps(s, p))
            .child(try_it)
            .child(welcome::footer(s, p));
    }
    view.child(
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
    .child(try_it)
    .child(group(
        p,
        "status",
        "Status",
        [
            item(p, "AI", "Rewrites the text you select.", ai),
            item(
                p,
                "Accessibility",
                "Needed to read and replace selected text.",
                access,
            ),
        ],
    ))
}
fn settings(s: &State, p: Paint) -> Page {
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
    Page::new()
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
            [
                item(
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
                ),
                item(
                    p,
                    "Quit WheelAI",
                    "Shortcuts stop working until you open it again.",
                    button(p, "Quit", |s: &mut State| {
                        s.cancel();
                        s.handle().quit()
                    }),
                ),
            ],
        ))
}
fn updates(s: &State, p: Paint) -> El {
    let action = match &s.update {
        update::Update::Unsupported => el(),
        update::Update::Ready(_) => primary(p, "Restart", State::restart),
        update::Update::Checking => button(p, "Checking…", |_: &mut State| {}),
        _ => button(p, "Check now", |s: &mut State| s.check_update(true)),
    };
    // About shows the version; this row only says how updates stand.
    let title = match s.update {
        update::Update::Unsupported => "Automatic updates",
        _ => "Check for updates",
    };
    let mut rows = vec![item(p, title, &s.update_note(), action)];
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
/// Who made WheelAI, with a link to the website.
const AUTHOR: (&str, &str) = ("Yogesh", "https://yogeshdesign.com/");
fn credit(p: Paint) -> El {
    let link = |words: &str, label: String| {
        text(words.to_string())
            .font(SMALL)
            .color(p.accent)
            .href(AUTHOR.1)
            .label(label)
            .help(AUTHOR.1)
    };
    line()
        .key("credit")
        .gap(4.)
        .mt(2.)
        .child(note(p, "Written with ❤️ by"))
        .child(link(AUTHOR.0, format!("{}, {}", AUTHOR.0, AUTHOR.1)))
}
fn about(s: &State, p: Paint) -> Page {
    let mood = if s.boops > 0 { Mood::Happy } else { Mood::Idle };
    Page::new()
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
                        ))
                        .child(credit(p)),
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
}
