#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod about;
mod action_form;
mod add_ai;
mod ai_page;
#[cfg(test)]
mod ai_tests;
mod apps;
mod beat;
mod bubble;
mod connect;
mod glyph;
mod history;
mod history_page;
mod icons;
mod insights_apps;
mod insights_page;
mod insights_streak;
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
mod scenes;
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
    History,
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
    /// The wheel's window, the bubble's and the places it can go.
    overlays: bubble::Overlays,
    settings: Preferences,
    location: Option<PathBuf>,
    tab: Tab,
    status: String,
    links: [providers::Link; ai::Kind::ALL.len()],
    /// Until when each AI rests after a limit or a busy reply, so the others go first.
    resting: [Option<Instant>; ai::Kind::ALL.len()],
    key: providers::KeyEntry,
    /// The AIs still being looked for on this computer.
    finding: Vec<ai::Kind>,
    /// What's typed in the AI page's search.
    ai_search: TextEdit,
    /// The AI being dragged to a new place on the list.
    reorder: Option<reorder::Reorder>,
    /// How tall each AI's row on the AI page is, for dragging one past another.
    row_heights: [f32; ai::Kind::ALL.len()],
    /// The sign-ins, key checks and tests of the AIs.
    connecting: connect::Connecting,
    /// When OpenRouter's free models were last read, in Unix seconds.
    free_read: u64,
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
    /// The update WheelAI has restarted for already, so it does so by itself only once.
    restarted_for: Option<String>,
    /// Whether an update went in and Home has yet to say so.
    updated: bool,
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
    /// Results kept on this computer, for the History page.
    history: history::Past,
    /// Which period the Insights page shows: an index into `insights_page::SPANS`.
    insights_span: usize,
    /// The kind of text whose Try › tip is open on the Insights page.
    insights_tip: Option<wheelai_core::Kind>,
    /// Whether the Insights page lists every app.
    insights_all_apps: bool,
}
/// Where the settings are kept. Tests have none, so they never read or write the real ones.
fn settings_folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    directories::ProjectDirs::from("app", "WheelAI", "WheelAI")
        .map(|p| p.config_dir().to_path_buf())
}
impl State {
    fn new() -> Self {
        Self::open(settings_folder())
    }
    /// The state WheelAI starts in, with the settings and counts kept in `folder`.
    fn open(folder: Option<PathBuf>) -> Self {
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
        // Unreadable settings can't say whether history is wanted, so it's left alone.
        let history = history::Past::load(path.as_ref().map(|_| &settings));
        // A preview reads the real preferences but never writes them: a newer build's file
        // would stop an older installed WheelAI from loading its settings.
        if snapshot() {
            path = None
        }
        Self {
            app: None,
            overlays: Default::default(),
            location: path,
            tab: Tab::Home,
            status,
            links: std::array::from_fn(|_| providers::Link::Checking),
            resting: [None; ai::Kind::ALL.len()],
            reorder: None,
            row_heights: [0.; ai::Kind::ALL.len()],
            connecting: Default::default(),
            free_read: 0,
            wheel_at: None,
            key: providers::KeyEntry::default(),
            finding: vec![],
            ai_search: TextEdit::new(""),
            login: login::Login::Checking,
            trusted: wheelai_platform::trusted(),
            update_ask: Default::default(),
            update_due: false,
            update_hidden: false,
            restarted_for: None,
            updated: false,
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
            history,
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
        self.save_history();
        update::stop();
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
        if tab == Tab::History {
            self.history_seen()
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
    /// Puts every setting back and deletes the saved AI keys, insights and history. Nothing is
    /// deleted unless the settings went back first; after that one failure doesn't stop the rest,
    /// and the first is returned.
    fn reset(&mut self) -> Result<(), &'static str> {
        let done = self.reset_with(|| ai::forget_all().map_err(|e| e.words));
        if self.settings.find_ais {
            self.finding.clear();
            self.links = std::array::from_fn(|_| providers::Link::Checking)
        }
        self.read_ais();
        done
    }
    fn reset_with(
        &mut self,
        forget_keys: impl FnOnce() -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        self.cancel();
        self.close_prompt();
        self.commit(Preferences::default())?;
        self.void(None);
        for kind in ai::Kind::ALL {
            self.set_tested(kind, None)
        }
        self.key = Default::default();
        let insights = self.clear_usage();
        let history = self.clear_history();
        forget_keys().and(history).and(insights)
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
/// The main window, and what closing it, quitting and opening WheelAI again do.
fn window() -> App<State> {
    let work = wheelai_platform::work_area();
    App::new(AppSpec {
        scenes: scenes::SCENES,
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
        s.leave_history();
        s.forget_update();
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
    })
}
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
    let mut state = State::new();
    // After a restart WheelAI is as it was: still paused, its window still closed.
    let closed = !snapshot() && state.read_note();
    // After setup WheelAI starts in the menu bar, unless macOS wants Accessibility again: then
    // the window opens with the steps.
    let quiet = state.settings.onboarding_done && !state.needs_access();
    let mut app = window();
    let h = app.handle();
    h.set_color_scheme(ui::scheme(&state.settings.appearance));
    let overlays = bubble::overlays(&mut app, &h);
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
        let unseen = !state.settings.menu_icon && (closed || login::at_login());
        let opens = tray::opens_window(quiet, tray.is_some(), unseen);
        if quiet && opens && !snapshot() {
            init.update(|s, _| s.show())
        }
        State {
            app: Some(init),
            overlays,
            tray,
            ..state
        }
    });
    h.update(|s, _| {
        s.read_ais();
        s.check_login();
        if let Err(e) = s.install(&s.settings.clone()) {
            s.status = e.into();
            s.show()
        }
    });
    #[cfg(windows)]
    if !snapshot() {
        shortcuts::keep_armed(h.clone())
    }
    keep_updated(h.clone());
    keep_ticking(h.clone());
    watch_access(h);
    app.run();
}
/// Looks for a new release shortly after launch, then every few hours.
fn keep_updated(h: AppHandle<State>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        update::tidy();
        loop {
            h.update(|s, _| {
                if s.settings.auto_update {
                    s.check_update(update::Ask::Timer)
                }
            });
            std::thread::sleep(update::EVERY);
        }
    });
}
/// Runs `State::tick` eight times a second for as long as WheelAI is open.
fn keep_ticking(h: AppHandle<State>) {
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
}
/// Accessibility can be granted or revoked at any time in System Settings.
fn watch_access(h: AppHandle<State>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = wheelai_platform::trusted();
            h.update_if(move |s, tx| {
                let changed = std::mem::replace(&mut s.trusted, now) != now;
                if changed {
                    tx.animated()
                }
                changed
            });
        }
    });
}
