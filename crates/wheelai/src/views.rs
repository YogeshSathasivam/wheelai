//! The main window: sidebar, toast and the Home, Settings and About pages.
use super::*;
use crate::mascot::{Mood, orbit};
use crate::ui::{self, *};
use rune::{
    Cx, El, Icon, ScrollSpec, SpringPair, Transition, col, el, icon, row, text, text_input,
};

pub fn paint(s: &State, cx: &Cx<State>) -> Paint {
    ui::for_system(ui::paint(&s.settings.appearance, cx.system_dark()), cx)
}
/// Each page, with its icon and the filled one it shows while chosen.
type Icons = (&'static Icon, &'static Icon);
const TABS: [(Tab, &str, Icons); 7] = [
    (Tab::Home, "Home", (&HOME, &HOME_ON)),
    (Tab::History, "History", (&CLOCK, &CLOCK_ON)),
    (Tab::Actions, "Actions", (&GRID, &GRID_ON)),
    (Tab::Ai, "AI", (&SPARK, &SPARK_ON)),
    (Tab::Insights, "Insights", (&CHART, &CHART_ON)),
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
        // The logo is a live Orbit: it thinks while an action runs, celebrates when it lands,
        // sleeps while paused and answers a tap.
        .child(tips::tappable(
            orbit(40., sidebar_mood(s))
                .square()
                .cheer(if s.boop_at.is_some() {
                    tips::boop(s.boops).1
                } else {
                    s.cheered
                })
                .boop(s.boops)
                .el(),
        ))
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
/// The widest a page grows, margins included: in a larger or full-screen window it stays this
/// wide, in the middle of the room beside the sidebar.
pub const PAGE_MAX: f32 = 960.;
/// The sidebar and the line beside it.
pub const SIDEBAR_W: f32 = 233.;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    crate::mascot::settle(cx);
    let p = paint(s, cx);
    // macOS draws the window buttons over the top of the sidebar; start below them.
    let top = if cx.titlebar_inset() > 0. { 46. } else { 18. };
    let (title, body) = match s.tab {
        Tab::Home => ("Home", home(s, p)),
        Tab::History => ("History", history_page::page(s, p, cx.system_hour_cycle())),
        Tab::Actions => ("Actions", pages::actions(s, p)),
        Tab::Ai => ("AI", ai_page::page(s, p)),
        Tab::Insights => (
            "Insights",
            insights_page::page(s, p, (cx.window_width() - SIDEBAR_W).min(PAGE_MAX)),
        ),
        Tab::Shortcuts => ("Shortcuts", shortcuts::page(s, p)),
        Tab::Settings => ("Settings", settings(s, p)),
        Tab::About => ("About", about(s, p)),
    };
    // Every section is keyed by the page and the window's visit, so switching page or bringing
    // the window forward plays the cascade: the title, then each section a beat after it.
    let visit = format!("{}-{}", s.tab as u8, s.visits);
    let enter = arrive(s.forward);
    let mut page = col()
        .w_full()
        .max_w(PAGE_MAX)
        .self_center()
        .gap(24.)
        .px(32.)
        .pt(top - 4.)
        .pb(8.)
        .child(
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
        Some(card) => content.child(card.grow(1.).w_full().max_w(PAGE_MAX).self_center()),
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
        .on_window_focus(|s: &mut State, on, _| s.active = on)
        .child(nav(s, p, top))
        .child(el().w(1.).h_full().fill(p.t.separator))
        .child(content)
        .children(crate::action_form::dialog(s, p))
        .children(history_page::warning(s, p))
}
/// An action's shortcut as keycaps, if it has one that's switched on.
pub fn binding(s: &State, action: &str) -> Option<Vec<String>> {
    s.settings
        .bindings
        .iter()
        .find(|b| b.action == action && b.enabled)
        .map(|b| shortcuts::caps(&b.key))
}
/// How the wheel opens, to finish a sentence such as "Select some text, then": words, and the
/// keys after them. `anywhere` is for text in other apps, where the floating button shows too.
pub fn opener(s: &State, anywhere: bool) -> (&'static str, Option<Vec<String>>) {
    match binding(s, "wheel") {
        Some(keys) => ("press", Some(keys)),
        None if anywhere && s.settings.floating => ("click the button beside it", None),
        None => ("open the wheel, once you've given it a shortcut", None),
    }
}
/// The keys `opener` or `binding` gave, or nothing.
pub fn keys(p: Paint, keys: Option<Vec<String>>) -> Option<El> {
    keys.map(|k| keycaps(p, &k))
}
/// The sidebar's Orbit: a tap's reply, else what WheelAI is doing right now. Unlike Home's, it
/// doesn't fret about setup, which Home explains.
fn sidebar_mood(s: &State) -> Mood {
    if s.boop_at.is_some() {
        return tips::boop(s.boops).0;
    }
    match s.stage {
        workflow::Stage::Busy => Mood::Thinking,
        workflow::Stage::Done => Mood::Happy,
        _ if s.paused => Mood::Sleepy,
        _ => Mood::Idle,
    }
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
/// The Try it walkthrough's second step, with whichever shortcuts are set.
fn pick_step(s: &State, p: Paint) -> El {
    let step = line().gap(6.);
    match (binding(s, "wheel"), binding(s, "rephrase")) {
        (Some(open), rephrase) => {
            let step = step.child(note(p, "2. Press")).child(keycaps(p, &open));
            match rephrase {
                Some(k) => step
                    .child(note(p, "and pick an action, or press"))
                    .child(keycaps(p, &k))
                    .child(note(p, "to rephrase.")),
                None => step.child(note(p, "and pick an action.")),
            }
        }
        (None, Some(k)) => step
            .child(note(p, "2. Press"))
            .child(keycaps(p, &k))
            .child(note(p, "to rephrase.")),
        (None, None) => step.child(note(
            p,
            "2. Press the shortcut you gave an action. The Shortcuts page sets one.",
        )),
    }
}
fn home(s: &State, p: Paint) -> Page {
    let trusted = s.trusted;
    // Windows asks no permission, so the row there is the shortcut that starts everything.
    let access = if cfg!(windows) {
        let set = s
            .settings
            .bindings
            .iter()
            .any(|b| b.action == "wheel" && b.enabled);
        let control = if set && !s.registered.is_empty() {
            status(p, "Working", p.good)
        } else {
            button(p, "Open Shortcuts", |s: &mut State| s.go(Tab::Shortcuts))
        };
        item(
            p,
            "Shortcut",
            "Opens the action wheel in any app.",
            line()
                .gap(10.)
                .child(match binding(s, "wheel") {
                    Some(k) => keycaps(p, &k),
                    None => note(p, "Not set"),
                })
                .child(control),
        )
    } else {
        item(
            p,
            "Accessibility",
            "Needed to read and replace selected text.",
            if trusted {
                status(p, "Allowed", p.good)
            } else {
                button(p, "Allow…", State::ask_trust)
            },
        )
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
                s.update_starts(),
                primary(p, "Restart", State::restart),
            )],
        ))
    } else if s.updated {
        view = view.child(
            line()
                .key("updated")
                .gap(8.)
                .child(icon(&CHECK, 15.).color(p.good))
                .child(note(p, format!("Updated to WheelAI {}", update::VERSION))),
        )
    }
    // A short walkthrough: select, act, undo, and what happens with nothing selected.
    let steps = col()
        .gap(4.)
        .child(note(p, "1. Select some of the text above."))
        .child(pick_step(s, p))
        .child(note(
            p,
            format!(
                "3. Not what you wanted? Press Undo within {} seconds.",
                s.settings.undo_seconds
            ),
        ))
        .child(note(
            p,
            "Nothing selected? WheelAI tells you and changes nothing.",
        ));
    let try_it = col()
        .gap(8.)
        .child(
            row()
                .justify_between()
                .center_y()
                .child(heading(p, "Try it here"))
                .child(button(p, "Reset", |s: &mut State| {
                    s.cancel();
                    s.scratch = TextEdit::new(SAMPLE)
                })),
        )
        .child(scratch)
        .child(steps);
    // The first run walks through setup; after it, Home shows how WheelAI is doing.
    if !s.settings.onboarding_done {
        return view
            .child(welcome::hero(s, p))
            .child(welcome::steps(s, p))
            .child(try_it)
            .child(welcome::footer(s, p));
    }
    let tip = if s.needs_access() {
        welcome::regrant(s, p)
    } else {
        tips::tip(s, p)
    };
    view.child(tips::greeting(s, p, orbit_mood(s)))
        .child(tip)
        .children(history_page::news(s, p))
        .child(try_it)
        .child(group(
            p,
            "status",
            "Status",
            [item(p, "AI", "Rewrites the text you select.", ai), access],
        ))
}
fn settings(s: &State, p: Paint) -> Page {
    let ps = &s.settings;
    let theme = ["System", "Light", "Dark"];
    let at = theme.iter().position(|v| *v == ps.appearance).unwrap_or(0);
    let moods = ["Lively", "Calm", "Minimal"];
    let mood = moods.iter().position(|v| *v == ps.personality).unwrap_or(0);
    let side = wheelai_core::SIDES.iter().position(|v| *v == ps.bubble);
    let side = side.unwrap_or(0);
    let how = [
        "Celebrates each action and answers taps.",
        "A gentle nod when an action lands.",
        "Holds still and pages appear without sliding. Its face still reacts.",
    ][mood];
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
                item(
                    p,
                    "Orbit's animation",
                    how,
                    segmented(p, "personality", &moods, mood, |s: &mut State, v| {
                        // The sidebar's Orbit shows off the new personality straight away.
                        s.change(|p| p.personality = v.into());
                        tips::show_off(s)
                    }),
                ),
                item(
                    p,
                    "Orbit's bubble",
                    "Where on the screen it shows. You can also drag it there.",
                    segmented(p, "bubble", &wheelai_core::SIDES, side, State::choose_side),
                ),
                login::item_view(s, p),
                tray::item_view(s, p),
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
        .child(group(
            p,
            "excluded",
            "Never use in",
            crate::apps::rows(s, p),
        ))
        .child(updates(s, p))
        .child(group(
            p,
            "reset",
            "",
            [
                item(
                    p,
                    "Reset all settings",
                    "Shortcuts, actions and preferences return to their defaults, saved AI keys are deleted, and insights and history are cleared.",
                    danger(p, "Reset…", |s: &mut State| s.ask(history::Ask::Reset)),
                ),
                item(
                    p,
                    "Quit WheelAI",
                    "Shortcuts stop working until you open it again.",
                    button(p, "Quit", |s: &mut State| {
                        s.wind_down();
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
        update if update.working() => spinner(p, 14.),
        _ => button(p, "Check now", |s: &mut State| {
            s.check_update(update::Ask::Settings)
        }),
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
            "Downloads new releases from GitHub and restarts WheelAI while you're away.",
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
fn link(p: Paint, words: &str, url: &'static str, label: String) -> El {
    text(words.to_string())
        .font(SMALL)
        .color(p.accent_text)
        .href(url)
        .label(label)
        .help(url)
}
fn credit(p: Paint) -> El {
    line()
        .key("credit")
        .gap(4.)
        .mt(2.)
        .child(note(p, "Written with ❤️ by"))
        .child(link(
            p,
            AUTHOR.0,
            AUTHOR.1,
            format!("{}, {}", AUTHOR.0, AUTHOR.1),
        ))
}
/// WheelAI's own website, shown by its address.
fn website(p: Paint) -> El {
    let shown = update::WEBSITE
        .trim_start_matches("https://")
        .trim_end_matches('/');
    link(
        p,
        shown,
        update::WEBSITE,
        format!("WheelAI website, {shown}"),
    )
    .key("website")
}
fn about(s: &State, p: Paint) -> Page {
    let (mood, cheer) = tips::boop(s.boops);
    let said = tips::boop_words(s.boops).filter(|_| s.boop_at.is_some());
    let mut who = col()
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
        .child(credit(p))
        .child(website(p));
    // A tapping milestone gets a word from Orbit.
    if let Some(words) = said {
        who = who.child(
            text(words)
                .key(format!("said-{}", s.boops))
                .font(LABEL)
                .color(p.accent_text)
                .mt(4.)
                .transition(pop()),
        )
    }
    let kept = if s.settings.keep_history {
        let days = history_page::days(s.settings.history_days);
        item(
            p,
            format!("Results kept for {days}, on this computer only"),
            "Copy or delete them on the History page, or turn it off there. No clipboard monitoring, keystroke logging or analytics.",
            el(),
        )
    } else {
        item(
            p,
            "Nothing kept",
            "No history, clipboard monitoring, keystroke logging or analytics.",
            el(),
        )
    };
    Page::new()
        .child(
            line()
                .gap(18.)
                .child(tips::tappable(
                    orbit(88., mood).square().cheer(cheer).boop(s.boops).el(),
                ))
                .child(who),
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
                kept,
                item(
                    p,
                    "Locked-down AI",
                    "Every AI gets only the instruction and the selected text: no tools, web search or access to your files. Keys stay in your system's password store.",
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
        .child(note(
            p,
            "AI names and logos belong to their owners and only show which service you're using. WheelAI isn't affiliated with them.",
        ))
}
