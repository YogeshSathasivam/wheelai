#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod login;
#[cfg(test)]
mod native_tests;
mod pages;
mod panel;
mod providers;
mod shortcuts;
mod ui;
mod update;
mod views;
mod workflow;
use panel::Panel;
use rune::{
    App, AppHandle, AppSpec, DisplayTarget, KeyPolicy, OverlayHandle, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, ShortcutId, TextEdit, Tray, TrayEvent, TrayIcon, TrayItem,
    TraySpec,
};
use shortcuts::Editor;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};
use wheelai_codex as ai;
use wheelai_core::{Preferences, Transaction, Undo};
use wheelai_platform::{Marker, Snapshot};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Home,
    Actions,
    Ai,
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
    links: [providers::Link; 2],
    login: login::Login,
    /// Whether macOS lets WheelAI read and edit other apps; checked every second.
    trusted: bool,
    update: update::Update,
    tray: Option<std::sync::Arc<Tray>>,
    paused: bool,
    registered: Vec<ShortcutId>,
    editor: Editor,
    name: TextEdit,
    instruction: TextEdit,
    editing: Option<String>,
    exclusion: TextEdit,
    slot: usize,
    scratch: TextEdit,
    local: Option<workflow::Local>,
    local_undo: Option<workflow::LocalUndo>,
    pending: Option<Transaction<Snapshot>>,
    undo: Option<Undo<Snapshot>>,
    job: Option<Arc<AtomicBool>>,
    stage: workflow::Stage,
    since: Instant,
    marker: Option<(Marker, Instant)>,
    floating_visible: bool,
    suppressed: bool,
}
impl State {
    fn new() -> Self {
        let mut path = directories::ProjectDirs::from("app", "WheelAI", "WheelAI")
            .map(|p| p.config_dir().join("preferences.json"));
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
            links: [providers::Link::Checking, providers::Link::Checking],
            login: login::Login::Checking,
            trusted: wheelai_platform::trusted(),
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
            editing: None,
            exclusion: TextEdit::new(""),
            slot: 0,
            scratch: TextEdit::new(SAMPLE),
            local: None,
            local_undo: None,
            pending: None,
            undo: None,
            job: None,
            stage: workflow::Stage::Hidden,
            since: Instant::now(),
            marker: None,
            floating_visible: false,
            suppressed: false,
            settings,
        }
    }
    fn handle(&self) -> AppHandle<State> {
        self.app.as_ref().unwrap().clone()
    }
    /// Shows the Shortcuts page in the main window.
    fn open_keys(&mut self) {
        self.cancel();
        self.go(Tab::Shortcuts);
        self.handle().open()
    }
    /// Moves to a page, ending any shortcut recording or test left on the Shortcuts page.
    fn go(&mut self, tab: Tab) {
        if tab != self.tab {
            self.end_recording()
        }
        self.tab = tab;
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
        if let Err(e) = p.save(&path) {
            if shortcuts {
                self.install(&self.settings.clone())?;
            }
            return Err(e);
        }
        if self.settings.excluded != p.excluded || self.settings.floating != p.floating {
            self.cancel()
        }
        self.settings = p;
        Ok(())
    }
}

fn tray(h: AppHandle<State>) -> Option<Tray> {
    let mut pixels = vec![];
    for y in -22..22 {
        for x in -22..22 {
            let r = (x as f32).hypot(y as f32);
            let angle = (y as f32).atan2(x as f32);
            let alpha = if r < 5. || (9.0..20.).contains(&r) && (angle * 4.).cos().abs() > 0.24 {
                255
            } else {
                0
            };
            pixels.extend([65, 159, 230, alpha]);
        }
    }
    let icon = TrayIcon::rgba(44, 44, pixels).template(true);
    let menu = menu(None);
    Tray::new(
        TraySpec::new("app.wheelai.desktop", "WheelAI", icon)
            .tooltip("WheelAI")
            .menu(menu),
        move |event| match event {
            TrayEvent::Menu(id) => match id.as_str() {
                "quit" => h.update(|s, tx| {
                    s.cancel();
                    ai::shutdown();
                    tx.quit()
                }),
                "pause" => h.update(|s, _| s.toggle_pause()),
                "keys" => h.update(|s, _| s.open_keys()),
                "restart" => h.update(|s, _| s.restart()),
                _ => h.open(),
            },
            TrayEvent::Activate { .. } => h.open(),
            _ => {}
        },
    )
    .ok()
}
/// The menu-bar menu; `ready` is a newer version waiting for a restart.
fn menu(ready: Option<&str>) -> Vec<TrayItem> {
    let mut items = vec![];
    if let Some(v) = ready {
        items.push(TrayItem::action(
            "restart",
            format!("Restart to Update to {v}"),
        ));
        items.push(TrayItem::Separator);
    }
    items.extend([
        TrayItem::action("open", "Open WheelAI"),
        TrayItem::action("keys", "Keyboard Shortcuts…"),
        TrayItem::Separator,
        TrayItem::action("pause", "Pause or Resume"),
        TrayItem::action("quit", "Quit WheelAI"),
    ]);
    items
}
impl State {
    fn update_menu(&self) {
        if let (Some(tray), update::Update::Ready(v)) = (&self.tray, &self.update) {
            tray.set_menu(menu(Some(v)))
        }
    }
}
/// Whether this run only renders a preview (`--snap`).
fn snapshot() -> bool {
    std::env::args().any(|a| a == "--snap")
}
/// Headless previews of each page: `wheelai --snap out.png --scene actions`.
type Scene = (&'static str, fn(&mut State));
const SCENES: &[Scene] = &[
    ("home", |s| s.tab = Tab::Home),
    ("actions", |s| s.tab = Tab::Actions),
    ("ai", |s| {
        s.tab = Tab::Ai;
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    ("shortcuts", |s| s.tab = Tab::Shortcuts),
    ("settings", |s| s.tab = Tab::Settings),
    ("about", |s| s.tab = Tab::About),
];
fn main() {
    let state = State::new();
    let quiet = state.settings.onboarding_done;
    let mut app = App::new(AppSpec {
        scenes: SCENES,
        ..AppSpec::new("WheelAI", (720., 560.), State::new, views::view)
    })
    .keep_running()
    .accessory()
    .on_key_capture(shortcuts::record_key)
    .on_close(|s, _| {
        s.end_recording();
        if s.local.is_some() || s.local_undo.is_some() {
            s.cancel()
        }
        // Opening the window adds a Dock icon; closing it goes back to the menu bar only.
        if let Some(h) = &s.app {
            h.set_dock_icon(false)
        }
    });
    let h = app.handle();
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
    let tray = if snapshot() {
        None
    } else {
        tray(h.clone()).map(std::sync::Arc::new)
    };
    if quiet && tray.is_some() {
        app = app.windowless()
    }
    let init = h.clone();
    let shared = tray.clone();
    let app = app.init(move || State {
        app: Some(init),
        overlay: Some(overlay),
        tray: shared,
        ..state
    });
    h.update(|s, _| {
        s.refresh_all();
        s.check_login();
        if let Err(e) = s.install(&s.settings.clone()) {
            s.status = e.into();
            s.handle().open()
        }
    });
    let trust = h.clone();
    let updates = h.clone();
    // Look for a new release shortly after launch, then every few hours.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        loop {
            updates.update(|s, _| {
                if s.settings.auto_update {
                    s.check_update(false)
                }
            });
            std::thread::sleep(update::EVERY);
        }
    });
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(125));
            h.update_if(|s, _| s.tick());
        }
    });
    // Accessibility can be granted or revoked at any time in System Settings.
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = wheelai_platform::trusted();
            trust.update_if(move |s, _| std::mem::replace(&mut s.trusted, now) != now);
        }
    });
    app.run();
    drop(tray);
}
