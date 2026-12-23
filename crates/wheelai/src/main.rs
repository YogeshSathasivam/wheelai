#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod action_form;
mod ai_page;
mod apps;
mod beat;
mod glyph;
mod icons;
mod insights_apps;
mod insights_page;
mod install;
mod login;
mod logos;
mod mascot;
#[cfg(test)]
mod native_tests;
mod os;
mod pages;
mod panel;
mod panel_search;
mod panel_wheel;
mod prompts;
mod providers;
mod reaction;
mod reorder;
#[cfg(windows)]
mod setup;
mod shortcuts;
mod status;
mod tally;
mod tips;
mod tray;
mod ui;
mod update;
mod views;
mod welcome;
mod wheel_editor;
mod workflow;
use panel::Panel;
use rune::{
    App, AppHandle, AppSpec, DisplayTarget, KeyPolicy, OverlayHandle, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, ShortcutId, TextEdit, Tray,
};
use shortcuts::Editor;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};
use wheelai_ai as ai;
use wheelai_core::{Preferences, Transaction, Undo};
use wheelai_platform::{Marker, Snapshot};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Home,
    Actions,
    Ai,
    Insights,
    Shortcuts,
    Settings,
    About,
}
/// The text the Try it field starts with.
const SAMPLE: &str = "hey, i looked at the new designs and they mostly look fine but the header feels off, can we chat tmrw?";

struct State {
    app: Option<AppHandle<State>>,
    overlay: Option<OverlayHandle<Panel>>,
    settings: Preferences,
    location: Option<PathBuf>,
    tab: Tab,
    status: String,
    links: [providers::Link; ai::Kind::ALL.len()],
    /// Until when each AI rests after a limit or a busy reply, so the others go first.
    resting: [Option<Instant>; ai::Kind::ALL.len()],
    key: providers::KeyEntry,
    /// The AI being dragged to a new place on the list.
    reorder: Option<reorder::Reorder>,
    /// The action whose row in Your wheel the pointer is over.
    wheel_at: Option<String>,
    login: login::Login,
    /// Whether macOS lets WheelAI read and edit other apps; checked every second.
    trusted: bool,
    update: update::Update,
    /// Who asked for the latest update check.
    update_ask: update::Ask,
    /// Whether Orbit's message has yet to say how the update stands.
    update_due: bool,
    /// Whether the update's progress was hidden, until someone asks again.
    update_hidden: bool,
    /// The update's progress in Orbit's message, while it shows.
    update_words: Option<rune::LiveText>,
    /// The icon beside the clock, unless it's hidden. Dropping it takes it away.
    tray: Option<Tray>,
    paused: bool,
    registered: Vec<ShortcutId>,
    editor: Editor,
    name: TextEdit,
    instruction: TextEdit,
    /// The icon picked for the action being added or edited.
    icon: String,
    /// The built-in action whose prompt is open in Actions ▸ Library, and the prompt as typed.
    prompt_for: Option<String>,
    prompt_text: TextEdit,
    /// Installed apps and their icons, for Settings ▸ Never use in.
    apps: apps::Apps,
    editing: Option<String>,
    /// The Create action dialog, while it's open.
    form: Option<action_form::Form>,
    scratch: TextEdit,
    local: Option<workflow::Local>,
    local_undo: Option<workflow::LocalUndo>,
    pending: Option<Transaction<Snapshot>>,
    undo: Option<Undo<Snapshot>>,
    job: Option<Arc<AtomicBool>>,
    stage: workflow::Stage,
    since: Instant,
    /// When Orbit last blinked.
    beaten: Instant,
    /// Whether the window is the one in use, rather than behind another app's or closed.
    active: bool,
    marker: Option<(Marker, Instant)>,
    floating_visible: bool,
    suppressed: bool,
    /// How many times Orbit has been tapped, on Home or About; each tap gets a reply.
    boops: u32,
    /// When Orbit was last tapped: its reply shows for a few seconds.
    boop_at: Option<Instant>,
    /// Which tip Home shows; a new one each time the window opens.
    tip: usize,
    /// Whether the last tip came from the back button, so the next one slides in from the left.
    tip_back: bool,
    /// The Undo button's countdown while it shows.
    undo_left: Option<rune::LiveText>,
    /// The running action and its language, to say what changed once it's done.
    doing: (String, String),
    /// Which waiting words the busy capsule shows.
    busy_phase: usize,
    /// How Orbit celebrated the last rewrite, which the sidebar's Orbit echoes.
    cheered: mascot::Cheer,
    /// The menu-bar glyph now showing.
    glyph: glyph::Glyph,
    /// Whether the last page change went down the sidebar, so the new page rises from below.
    forward: bool,
    /// How many times the window has been brought forward; each time its page arrives afresh.
    visits: u32,
    /// Whether a rewrite has gone through since launch: the first run's last step.
    tried: bool,
    /// The first run's steps done, and when the latest one was, so Orbit can cheer it.
    cheer: (Option<usize>, Option<Instant>),
    /// When a missing AI app was last looked for.
    rechecked: Instant,
    /// When AIs that couldn't be reached were last tried again.
    retried: Instant,
    /// Whether Accessibility was asked for since launch: the guide's first step.
    asked_access: bool,
    /// Whether one of WheelAI's shortcuts has fired since launch: the first step on Windows.
    heard_shortcut: bool,
    /// Usage counted on this computer, for the Insights page.
    tally: tally::Tally,
    /// Which period the Insights page shows: an index into `insights_page::SPANS`.
    insights_span: usize,
    /// The kind of text whose Try › tip is open on the Insights page.
    insights_tip: Option<wheelai_core::Kind>,
    /// Whether the Insights page lists every app.
    insights_all_apps: bool,
}
impl State {
    fn new() -> Self {
        let folder = directories::ProjectDirs::from("app", "WheelAI", "WheelAI")
            .map(|p| p.config_dir().to_path_buf());
        let mut path = folder.as_ref().map(|f| f.join("preferences.json"));
        let mut status = String::new();
        let settings = path
            .as_ref()
            .ok_or("Settings folder unavailable")
            .and_then(|p| Preferences::load(p))
            .unwrap_or_else(|err| {
                status = err.into();
                path = None;
                Preferences::default()
            });
        mascot::set_personality(&settings.personality);
        // A preview reads the real preferences but never writes them: a newer build's file
        // would stop an older installed WheelAI from loading its settings.
        if snapshot() {
            path = None
        }
        Self {
            app: None,
            overlay: None,
            location: path,
            tab: Tab::Home,
            status,
            links: std::array::from_fn(|_| providers::Link::Checking),
            resting: [None; ai::Kind::ALL.len()],
            reorder: None,
            wheel_at: None,
            key: providers::KeyEntry::default(),
            login: login::Login::Checking,
            trusted: wheelai_platform::trusted(),
            update_ask: Default::default(),
            update_due: false,
            update_hidden: false,
            update_words: None,
            update: if update::RELEASED {
                update::Update::Idle
            } else {
                update::Update::Unsupported
            },
            tray: None,
            paused: false,
            registered: vec![],
            editor: Editor::default(),
            name: TextEdit::new(""),
            instruction: TextEdit::new(""),
            icon: String::new(),
            prompt_for: None,
            prompt_text: TextEdit::new(""),
            apps: apps::Apps::default(),
            editing: None,
            form: None,
            forward: true,
            visits: 0,
            tried: false,
            cheer: (None, None),
            rechecked: Instant::now(),
            retried: Instant::now(),
            asked_access: false,
            heard_shortcut: false,
            scratch: TextEdit::new(SAMPLE),
            local: None,
            local_undo: None,
            pending: None,
            undo: None,
            job: None,
            stage: workflow::Stage::Hidden,
            since: Instant::now(),
            beaten: Instant::now(),
            active: false,
            marker: None,
            floating_visible: false,
            suppressed: false,
            boops: 0,
            boop_at: None,
            tip: 0,
            tip_back: false,
            undo_left: None,
            doing: Default::default(),
            busy_phase: 0,
            cheered: mascot::Cheer::Spin,
            glyph: glyph::Glyph::Idle,
            tally: tally::Tally::load(folder),
            insights_span: 1,
            insights_tip: None,
            insights_all_apps: false,
            settings,
        }
    }
    fn handle(&self) -> AppHandle<State> {
        self.app.as_ref().unwrap().clone()
    }
    /// Stops any action and the AI before WheelAI quits, however the quit came.
    fn wind_down(&mut self) {
        self.cancel();
        self.save_usage(true);
        ai::shutdown();
        self.finish_update()
    }
    /// Shows the Shortcuts page in the main window.
    fn open_keys(&mut self) {
        self.open_tab(Tab::Shortcuts)
    }
    /// Add on the wheel: closes it, leaving the selection as it was, and opens the window to
    /// create an action.
    pub(crate) fn create_from_wheel(&mut self, tx: &mut rune::Tx) {
        self.open_tab(Tab::Actions);
        self.create_action(action_form::Origin::Wheel);
        tx.focus("action-name", true)
    }
    /// Shows a page of the main window, bringing the window forward.
    fn open_tab(&mut self, tab: Tab) {
        self.cancel();
        self.go(tab);
        self.show()
    }
    /// Brings the window forward, its page arriving section by section.
    fn show(&mut self) {
        self.visits += 1;
        self.tip += 1;
        self.tip_back = false;
        self.forward = true;
        // The open window has a Dock icon and the app menu (⌘Q); closing it returns to the
        // menu bar only.
        let h = self.handle();
        h.set_dock_icon(true);
        h.open()
    }
    /// Registers this exact build for Accessibility and shows macOS's own prompt, or the
    /// Accessibility list in System Settings when macOS won't prompt again.
    fn ask_trust(&mut self) {
        self.asked_access = true;
        if !wheelai_platform::request_trust() {
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("/usr/bin/open")
                .arg(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                )
                .spawn();
        }
    }
    /// Moves to a page, ending any shortcut recording or test left on the Shortcuts page.
    fn go(&mut self, tab: Tab) {
        if tab != self.tab {
            self.end_recording();
            self.forward = tab as u8 > self.tab as u8
        }
        self.tab = tab;
        // So apps kept out by bundle ID show by name; the folders are read once per launch.
        if tab == Tab::Settings && self.apps.list.is_empty() && !self.settings.excluded.is_empty() {
            self.load_apps()
        }
        // The Insights page shows each app with its icon.
        if tab == Tab::Insights && self.apps.list.is_empty() && self.tally.stats.has_apps() {
            self.load_apps()
        }
        self.status.clear()
    }
    fn change(&mut self, f: impl FnOnce(&mut Preferences)) {
        let mut p = self.settings.clone();
        f(&mut p);
        if let Err(e) = self.commit(p) {
            self.status = e.into()
        } else {
            self.status = "Saved".into()
        }
    }
    fn commit(&mut self, p: Preferences) -> Result<(), &'static str> {
        p.validate()?;
        let path = self
            .location
            .clone()
            .ok_or("Settings unavailable. Original file preserved.")?;
        let shortcuts = p.bindings != self.settings.bindings || p.tap_ms != self.settings.tap_ms;
        if shortcuts {
            self.install(&p)?;
        }
        // Put back before saving, so the switch never says the icon shows when it doesn't.
        let icon = p.menu_icon != self.settings.menu_icon;
        let tray = match &self.app {
            Some(h) if icon && p.menu_icon => {
                Some(tray::tray(h.clone(), self).ok_or(os::ICON_FAILED)?)
            }
            _ => None,
        };
        if let Err(e) = p.save(&path) {
            if shortcuts {
                self.install(&self.settings.clone())?;
            }
            return Err(e);
        }
        if self.settings.excluded != p.excluded || self.settings.floating != p.floating {
            self.cancel()
        }
        if self.settings.appearance != p.appearance
            && let Some(h) = &self.app
        {
            h.set_color_scheme(ui::scheme(&p.appearance))
        }
        if icon {
            self.tray = tray
        }
        mascot::set_personality(&p.personality);
        self.settings = p;
        Ok(())
    }
}

/// Whether this run only renders a preview (`--snap`).
fn snapshot() -> bool {
    std::env::args().any(|a| a == "--snap")
}
/// The window's first size, with room for the Insights page's figures and calendar.
const WINDOW: (f32, f32) = (1200., 860.);
/// The smallest the window can be, so a page never squeezes below its design.
const SMALLEST: (f32, f32) = (1080., 780.);
/// The title bar and borders around the window's content, with a little to spare.
const FRAME: (f32, f32) = (16., 48.);
/// `size`, unless the screen has less room for windows (a small laptop at a large scale): then
/// what fits, never below Rune's own floor.
fn fit(size: (f32, f32), work: Option<(f32, f32)>) -> (f32, f32) {
    let Some((w, h)) = work else { return size };
    (
        size.0.min(w - FRAME.0).max(420.),
        size.1.min(h - FRAME.1).max(400.),
    )
}
/// The window's first size on this screen.
fn first_window(work: Option<(f32, f32)>) -> (f32, f32) {
    fit(WINDOW, work)
}
/// The smallest the window can be on this screen.
fn min_window(work: Option<(f32, f32)>) -> (f32, f32) {
    fit(SMALLEST, work)
}
/// Headless previews of each page: `wheelai --snap out.png --scene actions`.
type Scene = (&'static str, fn(&mut State));
const SCENES: &[Scene] = &[
    ("home", |s| s.tab = Tab::Home),
    ("actions", |s| s.tab = Tab::Actions),
    ("ai", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter", "copilot"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // Codex dragged partway down past OpenRouter.
    ("drag", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter", "copilot"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        s.reorder = Some(reorder::Reorder {
            list: reorder::List::Ais,
            from: 0,
            to: 1,
            dy: 70.,
        })
    }),
    // Codex out of uses until later, with OpenRouter standing in.
    ("spent", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter"].map(wheelai_core::Ai::new).into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        if let providers::Link::Ready(a) = &mut s.links[ai::Kind::Codex.index()] {
            a.usage = Some(ai::Usage {
                used: 100,
                resets_at: Some(ai::now() + 12_000),
            })
        }
    }),
    // The first run on a computer with no AI app: the free way in comes first.
    ("start", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = false;
        s.settings.ais = ["codex", "copilot"].map(wheelai_core::Ai::new).into();
        for k in [ai::Kind::Codex, ai::Kind::Copilot] {
            s.links[k.index()] = providers::Link::Failed("Install Codex")
        }
    }),
    // The Anthropic sign-in, signed out, with an Anthropic key below it as its backup.
    ("anthropic-signin", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["anthropic-signin", "anthropic"]
            .map(wheelai_core::Ai::new)
            .into();
        let model = ai::Model {
            id: "claude-haiku-5-5".into(),
            name: "Claude Haiku 5.5".into(),
            detail: String::new(),
            cost: 0,
            efforts: vec![],
        };
        s.links[ai::Kind::AnthropicSignIn.index()] =
            providers::Link::Failed("Sign in to Anthropic");
        s.links[ai::Kind::Anthropic.index()] = providers::Link::Ready(ai::Account {
            label: "Key ending 1234".into(),
            models: vec![model],
            usage: None,
        });
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // The Anthropic sign-in with no `ant` app installed yet.
    ("anthropic-install", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "anthropic-signin"]
            .map(wheelai_core::Ai::new)
            .into();
        s.links[ai::Kind::AnthropicSignIn.index()] = providers::Link::Failed("Install the ant app");
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // A free OpenRouter account first, with a Groq key being pasted as its backup.
    ("keys", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["openrouter", "codex", "groq"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        s.ask_key(ai::Kind::Groq)
    }),
    // Actions ▸ Library with Friendly's prompt rewritten and open; render it tall to reach it.
    ("prompt", |s| {
        s.tab = Tab::Actions;
        let _ = s
            .settings
            .set_prompt("friendly", "Make this warm, and keep my sign-off.");
        s.open_prompt("friendly")
    }),
    // A wheel action dragged two places down, mid-drag, with room for one more.
    ("wheel-drag", |s| {
        s.tab = Tab::Actions;
        s.settings.wheel.truncate(6);
        s.reorder = Some(reorder::Reorder {
            list: reorder::List::Wheel,
            from: 0,
            to: 2,
            dy: 86.,
        });
    }),
    // The Create action dialog as the wheel's Add opens it, partly filled in.
    ("create", |s| {
        s.tab = Tab::Actions;
        s.settings.wheel.truncate(5);
        s.create_action(action_form::Origin::Wheel);
        s.name = TextEdit::new("Say yes");
        s.icon = "rocket-launch".into();
    }),
    // A full wheel, and a name that's taken.
    ("create-full", |s| {
        s.tab = Tab::Actions;
        s.create_action(action_form::Origin::Library);
        s.name = TextEdit::new("Shorten");
        s.instruction = TextEdit::new("Cut it to one line.");
        s.save_action();
    }),
    ("prompt-translate", |s| {
        s.tab = Tab::Actions;
        s.open_prompt("translate")
    }),
    // The Insights page with a month of sample use, with nothing counted, and switched off.
    ("insights", |s| {
        s.tab = Tab::Insights;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    ("insights-empty", |s| s.tab = Tab::Insights),
    ("insights-off", |s| {
        s.tab = Tab::Insights;
        s.settings.keep_usage = false;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    // Its apps and kinds of text: a Try › tip open and every app listed, then apps not counted.
    ("insights-apps", |s| {
        s.tab = Tab::Insights;
        s.insights_tip = Some(wheelai_core::Kind::Code);
        s.insights_all_apps = true;
        #[cfg(debug_assertions)]
        insights_page::preview(s);
        // No code yet, so Code offers its tip.
        let st = &mut s.tally.stats;
        for d in st.days.values_mut().chain([&mut st.total]) {
            d.kinds.remove("code");
        }
    }),
    ("insights-no-apps", |s| {
        s.tab = Tab::Insights;
        s.settings.count_apps = false;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    ("shortcuts", |s| s.tab = Tab::Shortcuts),
    ("settings", |s| s.tab = Tab::Settings),
    ("updating", |s| {
        s.tab = Tab::Settings;
        s.update = update::Update::Downloading("2.1.0".into(), Some(45))
    }),
    ("about", |s| s.tab = Tab::About),
    // Home once setup is done, and About at Orbit's tenth tap; neither is saved.
    ("ready", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true
    }),
    // Home after an update that macOS wants Accessibility for again, Settings opened once.
    ("access", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true;
        s.trusted = false;
        s.asked_access = true
    }),
    ("boop", |s| {
        s.tab = Tab::About;
        s.boops = 10;
        s.boop_at = Some(Instant::now())
    }),
    ("apps", |s| {
        // Settings ▸ Never use in with the picker open, apps read here so the frame has them.
        s.tab = Tab::Settings;
        s.preview_apps();
        s.apps.open = true
    }),
    ("skipped", |s| {
        s.tab = Tab::Settings;
        s.preview_apps()
    }),
];
fn main() {
    // Setup and uninstall end here; Settings ▸ Apps runs `wheelai.exe --uninstall`.
    #[cfg(windows)]
    if !snapshot() {
        setup::run()
    }
    // A second launch brings the running WheelAI forward instead (`on_reopen`). macOS keeps
    // its one copy through Launch Services.
    #[cfg(windows)]
    if !snapshot() && !rune::single_instance(setup::APP_ID) {
        return;
    }
    // The window, the taskbar and Alt+Tab show the icon build.rs embeds (resource 1).
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    let state = State::new();
    // After setup WheelAI starts in the menu bar, unless macOS wants Accessibility again, as it
    // does after every update: then the window opens with the steps.
    let quiet = state.settings.onboarding_done && !state.needs_access();
    let work = wheelai_platform::work_area();
    let mut app = App::new(AppSpec {
        scenes: SCENES,
        min_size: Some(min_window(work)),
        ..AppSpec::new("WheelAI", first_window(work), State::new, views::view)
    })
    .keep_running()
    .accessory()
    // ⌘W closes the window and the Edit keys reach AppKit panels; Rune's fields see them first.
    .standard_menus()
    .on_key_capture(shortcuts::record_key)
    .on_close(|s, _| {
        s.end_recording();
        if s.local.is_some() || s.local_undo.is_some() {
            s.cancel()
        }
        if let Some(h) = &s.app {
            h.set_dock_icon(false)
        }
    })
    // ⌘Q and the Dock's Quit end here too.
    .on_quit(|s, _| {
        s.wind_down();
        s.tray = None
    })
    // Opening WheelAI again while it runs, the way back in when its icon is hidden.
    .on_reopen(|s, showing, tx| {
        if showing {
            s.handle().open()
        } else {
            tx.animated();
            s.show()
        }
        true
    });
    let h = app.handle();
    h.set_color_scheme(ui::scheme(&state.settings.appearance));
    let overlay = app.overlay(
        OverlaySpec::new("WheelAI actions", (440., 440.), panel::view)
            .options(OverlayOptions {
                display: DisplayTarget::UnderPointer,
                placement: Some(OverlayPlacement::AtPointer {
                    offset: (-220., -220.),
                }),
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                // Debug builds may opt in to screen recording for visual testing.
                exclude_from_capture: !cfg!(debug_assertions)
                    || std::env::var_os("WHEELAI_CAPTURE").is_none(),
                prewarm: true,
                ..Default::default()
            })
            .animate_reveal()
            .on_key(panel::key),
        Panel::new(h.clone()),
    );
    let tray = if snapshot() || !state.settings.menu_icon {
        None
    } else {
        tray::tray(h.clone(), &state)
    };
    // How WheelAI was started is known only once it's launching, so a set-up one starts without
    // its window and opens it then if need be.
    if quiet && !snapshot() {
        app = app.windowless()
    } else {
        h.set_dock_icon(true)
    }
    let init = h.clone();
    let app = app.init(move || {
        // Staying out of sight is for people who hid the icon, not for one that wouldn't show.
        let unseen = !state.settings.menu_icon && login::at_login();
        let opens = tray::opens_window(quiet, tray.is_some(), unseen);
        if quiet && opens && !snapshot() {
            init.update(|s, _| s.show())
        }
        State {
            app: Some(init),
            overlay: Some(overlay),
            tray,
            ..state
        }
    });
    h.update(|s, _| {
        s.refresh_all();
        s.check_login();
        if let Err(e) = s.install(&s.settings.clone()) {
            s.status = e.into();
            s.show()
        }
    });
    let trust = h.clone();
    let updates = h.clone();
    #[cfg(windows)]
    if !snapshot() {
        shortcuts::keep_armed(h.clone())
    }
    // Look for a new release shortly after launch, then every few hours.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        update::tidy();
        loop {
            updates.update(|s, _| {
                if s.settings.auto_update {
                    s.check_update(update::Ask::Timer)
                }
            });
            std::thread::sleep(update::EVERY);
        }
    });
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(125));
            // What the tick changes in the window (a step done, a cheer over) animates too.
            h.update_if(|s, tx| {
                let changed = s.tick();
                if changed {
                    tx.animated()
                }
                s.beat() || changed
            });
        }
    });
    // Accessibility can be granted or revoked at any time in System Settings.
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = wheelai_platform::trusted();
            trust.update_if(move |s, tx| {
                let changed = std::mem::replace(&mut s.trusted, now) != now;
                if changed {
                    tx.animated()
                }
                changed
            });
        }
    });
    app.run();
}
