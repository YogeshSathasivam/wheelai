#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(test)]
mod native_tests;
mod pages;
mod panel;
mod shortcuts;
mod ui;
mod views;
mod workflow;
use panel::Panel;
use rune::{
    App, AppHandle, AppSpec, DisplayTarget, KeyPolicy, OverlayHandle, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, SharedWindowSpec, ShortcutId, TextEdit, Tray, TrayEvent,
    TrayIcon, TrayItem, TraySpec, WindowHandle,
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
    Start,
    General,
    Actions,
    Privacy,
    Connection,
    About,
}

struct State {
    app: Option<AppHandle<State>>,
    keys: Option<WindowHandle>,
    overlay: Option<OverlayHandle<Panel>>,
    settings: Preferences,
    location: Option<PathBuf>,
    tab: Tab,
    status: String,
    health: String,
    paused: bool,
    registered: Vec<ShortcutId>,
    editor: Editor,
    name: TextEdit,
    instruction: TextEdit,
    editing: Option<String>,
    language: TextEdit,
    exclusion: TextEdit,
    slot: usize,
    practice: TextEdit,
    demo: bool,
    undo_demo: Option<(String, Instant)>,
    pending: Option<Transaction<Snapshot>>,
    undo: Option<Undo<Snapshot>>,
    job: Option<Arc<AtomicBool>>,
    marker: Option<(Marker, Instant)>,
    floating_visible: bool,
    suppressed: bool,
    notification: Option<Instant>,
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
        Self {
            app: None,
            keys: None,
            overlay: None,
            location: path,
            tab: if settings.onboarding_done {
                Tab::General
            } else {
                Tab::Start
            },
            status,
            health: "Checking Codex…".into(),
            paused: false,
            registered: vec![],
            editor: Editor::default(),
            name: TextEdit::new(""),
            instruction: TextEdit::new(""),
            editing: None,
            language: TextEdit::new(&settings.language),
            exclusion: TextEdit::new(""),
            slot: 0,
            practice: TextEdit::new(ai::SAMPLE),
            demo: false,
            undo_demo: None,
            pending: None,
            undo: None,
            job: None,
            marker: None,
            floating_visible: false,
            suppressed: false,
            notification: None,
            settings,
        }
    }
    fn handle(&self) -> AppHandle<State> {
        self.app.as_ref().unwrap().clone()
    }
    fn open_keys(&mut self) {
        self.cancel();
        if let Some(w) = &self.keys {
            w.open();
            return;
        }
        let keys = self.handle().open_shared_window(
            SharedWindowSpec::new(
                "shortcuts",
                "Keyboard Shortcuts",
                (720., 620.),
                shortcuts::view,
            )
            .keep_running()
            .on_key_capture(shortcuts::record_key)
            .on_close_request(|s, _| {
                s.end_recording();
                rune::CloseResponse::Close
            }),
        );
        self.keys = Some(keys);
    }
    fn health(&mut self) {
        let handle = self.handle();
        self.health = "Checking Codex…".into();
        std::thread::spawn(move || {
            let result = ai::health().unwrap_or_else(|e| e);
            handle.update(move |s, _| s.health = result.into());
        });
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
        let login = p.login != self.settings.login;
        let result = if login && rune::login_item::set_enabled(p.login).is_err() {
            Err("Launch at login unavailable")
        } else {
            p.save(&path)
        };
        if let Err(e) = result {
            if shortcuts {
                self.install(&self.settings.clone())?;
            }
            if login {
                let _ = rune::login_item::set_enabled(self.settings.login);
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
    let menu = vec![
        TrayItem::action("open", "WheelAI Preferences"),
        TrayItem::action("keys", "Keyboard Shortcuts…"),
        TrayItem::action("ai", "Codex connection…"),
        TrayItem::Separator,
        TrayItem::action("pause", "Pause or resume"),
        TrayItem::action("quit", "Quit WheelAI"),
    ];
    Tray::new(
        TraySpec::new("app.wheelai.desktop", "WheelAI", icon)
            .tooltip("WheelAI")
            .menu(menu),
        move |event| match event {
            TrayEvent::Menu(id) => match id.as_str() {
                "quit" => h.update(|s, tx| {
                    s.cancel();
                    tx.quit()
                }),
                "pause" => h.update(|s, _| s.toggle_pause()),
                "keys" => h.update(|s, _| s.open_keys()),
                "ai" => {
                    h.update(|s, _| s.tab = Tab::Connection);
                    h.open()
                }
                _ => h.open(),
            },
            TrayEvent::Activate { .. } => h.open(),
            _ => {}
        },
    )
    .ok()
}
/// Headless previews of each page: `wheelai --snap out.png --scene actions`.
type Scene = (&'static str, fn(&mut State));
const SCENES: &[Scene] = &[
    ("start", |s| s.tab = Tab::Start),
    ("general", |s| s.tab = Tab::General),
    ("actions", |s| s.tab = Tab::Actions),
    ("connection", |s| s.tab = Tab::Connection),
    ("privacy", |s| s.tab = Tab::Privacy),
    ("about", |s| s.tab = Tab::About),
];
fn main() {
    let state = State::new();
    let quiet = state.settings.onboarding_done;
    let mut app = App::new(AppSpec {
        scenes: SCENES,
        ..AppSpec::new("WheelAI", (780., 600.), State::new, views::view)
    })
    .keep_running()
    .accessory()
    .on_close(|s, _| {
        if s.demo {
            s.cancel()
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
                exclude_from_capture: true,
                ..Default::default()
            })
            .on_key(panel::key),
        Panel::new(h.clone()),
    );
    let tray = if std::env::args().any(|a| a == "--snap") {
        None
    } else {
        tray(h.clone())
    };
    if quiet && tray.is_some() {
        app = app.windowless()
    }
    let init = h.clone();
    let app = app.init(move || State {
        app: Some(init),

        overlay: Some(overlay),
        ..state
    });
    h.update(|s, _| {
        s.health();
        if let Err(e) = s.install(&s.settings.clone()) {
            s.status = e.into();
            s.handle().open()
        }
    });
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(125));
            h.update_if(|s, _| s.tick());
        }
    });
    app.run();
    drop(tray);
}
