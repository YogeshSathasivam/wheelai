//! The floating overlay: its state and keys, the language picker and status. The wheel and its
//! list form are drawn in `panel_wheel.rs`, Search in `panel_search.rs`.
use super::*;
use crate::mascot::{Cheer, Mood, orbit, turn_to};
use crate::status::{self, Fix};
use crate::ui::{self, *};
use rune::{
    Cx, El, Haptic, ImpactStrength, Key, KeyEvent, PhysicalInput, PhysicalKeyCode as Code,
    SystemMaterial, Tween, Tx, TxHandler, col, el, icon, row, text, text_input,
};

pub enum Mode {
    /// Nothing, while the window is hidden.
    Gone,
    Floating,
    Wheel,
    Input(String),
    /// Search on the wheel: what's typed is in `input`.
    Search,
    /// An action running: its id and name.
    Busy(String, String),
    /// What changed, and how Orbit celebrates it.
    Done(String, Cheer),
    /// The field is read-only: the result, to copy.
    Copy(String),
    /// The app did not take the edit: why, and the result to copy.
    Failed(String, String),
    Copied,
    /// A short message, and the step that solves it when there is one.
    Message(String, Option<Fix>),
    /// An update on its way: how far it's got.
    Updating(rune::LiveText),
}
pub struct Panel {
    pub app: AppHandle<State>,
    pub mode: Mode,
    pub input: TextEdit,
    /// The actions on the wheel. Add and Search follow them, so the wheel has two more places.
    pub actions: Vec<(String, String)>,
    /// A line on what each action does, shown under its name on the wheel.
    pub blurbs: Vec<String>,
    /// Every action Search can find, on the wheel or not.
    pub library: Vec<crate::panel_search::Entry>,
    /// Which waiting words show while an action runs.
    pub phase: usize,
    /// Saved actions' icons.
    pub own: Own,
    pub at: usize,
    /// The highlight's angle, unwrapped so it always takes the short way round.
    pub turn: f32,
    pub list: bool,
    pub appearance: String,
    /// Recent translation languages, most recent first.
    pub recent: Vec<String>,
    /// The highlighted language, for the search text it was chosen under.
    pick: (usize, String),
    /// The edge of the screen the bubble comes from and leaves to.
    pub edge: crate::bubble::Side,
    /// The bubble is sliding away, or gone.
    pub away: bool,
    /// How much of the Undo time is left, drained by the renderer.
    pub undo: Option<Tween<[f32; 2]>>,
    /// The seconds of Undo left, on its button; `State::tick` counts them down.
    pub undo_left: Option<rune::LiveText>,
}
/// What the wheel and Search offer.
pub(crate) struct Choices {
    /// The wheel's actions, as id and name, and what each does.
    actions: Vec<(String, String)>,
    blurbs: Vec<String>,
    /// Everything Search can find: every rewrite this build offers and the saved actions, as id,
    /// name and what it does.
    library: Vec<(String, String, String)>,
}
impl Choices {
    pub(crate) fn of(p: &Preferences, blurb: impl Fn(&str) -> String) -> Self {
        Self {
            actions: p.wheel.iter().map(|id| (id.clone(), p.name(id))).collect(),
            blurbs: p.wheel.iter().map(|id| blurb(id)).collect(),
            library: p
                .actions()
                .into_iter()
                .filter(|(id, _)| p.wheelable(id))
                .map(|(id, name)| {
                    let blurb = blurb(&id);
                    (id, name, blurb)
                })
                .collect(),
        }
    }
}
impl Panel {
    pub fn new(app: AppHandle<State>, mode: Mode) -> Self {
        let panel = Self {
            app,
            mode,
            input: TextEdit::new(""),
            actions: vec![],
            blurbs: vec![],
            library: vec![],
            phase: 0,
            own: vec![],
            at: 0,
            turn: 0.,
            list: false,
            appearance: "System".into(),
            recent: vec![],
            pick: (0, String::new()),
            edge: Default::default(),
            away: false,
            undo: None,
            undo_left: None,
        };
        #[cfg(debug_assertions)]
        let panel = panel.preview();
        panel
    }
    /// Debug builds render any mode headlessly: `WHEELAI_PREVIEW=wheel wheelai --window …`.
    #[cfg(debug_assertions)]
    fn preview(mut self) -> Self {
        let Ok(mode) = std::env::var("WHEELAI_PREVIEW") else {
            return self;
        };
        let p = Preferences::default();
        self.offer(Choices::of(&p, |id| crate::reaction::blurb(id, "", None)));
        self.list = mode == "list";
        // The smallest wheel: one action, then Add and Search. Search before typing lists the
        // actions off the wheel first, so its wheel leaves some off.
        match mode.as_str() {
            "wheel-few" => {
                self.actions.truncate(1);
                self.blurbs.truncate(1)
            }
            "search-empty" => {
                self.actions.truncate(4);
                self.blurbs.truncate(4)
            }
            "search-long" => self.library.extend((1..=5).map(|n| {
                let words = format!("An action of your own, number {n}");
                (format!("user-{n}"), format!("My action {n}"), words)
            })),
            _ => {}
        }
        self.recent = vec!["Tamil".into(), "Spanish".into()];
        self.select(1);
        self.mode = match mode.as_str() {
            "wheel" | "list" | "wheel-few" => Mode::Wheel,
            "search" => {
                self.search_for("pro");
                Mode::Search
            }
            "search-empty" | "search-long" => Mode::Search,
            "input" => Mode::Input("translate".into()),
            "busy" | "busy-long" => {
                self.phase = if mode == "busy" { 0 } else { 3 };
                Mode::Busy("shorten".into(), "Shorten".into())
            }
            "done" | "done-fix" | "done-friendly" => {
                self.undo = Some(status::undo_track(8));
                self.undo_left = Some(rune::LiveText::new(status::undo_words(8)));
                match mode.as_str() {
                    "done" => Mode::Done("8 words shorter".into(), Cheer::Squish),
                    "done-fix" => Mode::Done("3 fixes".into(), Cheer::Nod),
                    _ => Mode::Done("Friendlier".into(), Cheer::Hearts),
                }
            }
            "copy" => Mode::Copy("Sample result".into()),
            "failed" => Mode::Failed(
                "This app didn't take the edit".into(),
                "Sample result".into(),
            ),
            "message" => Mode::Message("Select some text first".into(), None),
            "hint" => Mode::Message(
                "In VS Code, set Editor: Accessibility Support to on".into(),
                None,
            ),
            "access" => Mode::Message(
                "Allow Accessibility for WheelAI in System Settings".into(),
                Fix::of("Allow Accessibility"),
            ),
            "update" => Mode::Updating(rune::LiveText::new("Downloading WheelAI 2.1.0… 45%")),
            "fix" => Mode::Message("Install the Codex CLI".into(), Some(Fix::Ai)),
            _ => Mode::Floating,
        };
        self
    }
    /// Takes what the wheel and Search offer.
    pub(crate) fn offer(&mut self, c: Choices) {
        self.actions = c.actions;
        self.blurbs = c.blurbs;
        self.library = c.library
    }
    /// The wheel's places: its actions, then Add, then Search.
    pub fn places(&self) -> usize {
        self.actions.len() + 2
    }
    /// The name and short line of place `i`.
    pub(crate) fn place(&self, i: usize) -> (String, String) {
        let n = self.actions.len();
        match i {
            _ if i < n => (
                self.actions[i].1.clone(),
                self.blurbs.get(i).cloned().unwrap_or_default(),
            ),
            _ if i == n => (ADD.into(), "Create your own action".into()),
            _ => (SEARCH_NAME.into(), "Find any action, or just type".into()),
        }
    }
    fn select(&mut self, i: usize) {
        self.turn = turn_to(self.turn, i, self.places());
        self.at = i
    }
    /// Picks `i` under the pointer, with a trackpad tick when the pick moves.
    pub(crate) fn hover(i: usize) -> TxHandler {
        TxHandler::new(move |p: &mut Panel, tx: &mut Tx| {
            if p.at != i {
                p.select(i);
                tx.haptic(Haptic::Selection)
            }
        })
    }
    /// Runs `i` from a click, with a firmer tick as it's chosen.
    pub(crate) fn press(i: usize) -> impl Fn(&mut Panel, &mut Tx) {
        move |p: &mut Panel, tx: &mut Tx| {
            tx.haptic(Haptic::Impact(ImpactStrength::Light));
            p.choose(i, tx)
        }
    }
    /// Runs place `i`: its action, or Add or Search.
    fn choose(&mut self, i: usize, tx: &mut Tx) {
        let n = self.actions.len();
        if let Some((id, _)) = self.actions.get(i) {
            let id = id.clone();
            self.app.update(move |s, _| s.run(&id, ""))
        } else if i == n {
            self.add()
        } else if i == n + 1 {
            self.open_search("", tx)
        }
    }
    /// Closes the wheel, leaving the selection as it was, and opens the window to create an
    /// action.
    pub(crate) fn add(&self) {
        self.app.update(|s, tx| s.create_from_wheel(tx))
    }
    /// Translates into the highlighted language, or runs the highlighted action Search found.
    pub(crate) fn submit(&self) {
        let at = self.picked();
        match &self.mode {
            Mode::Input(id) => {
                if let Some(lang) = self.choices().get(at) {
                    self.run(id.clone(), lang.clone())
                }
            }
            Mode::Search => {
                if let Some(&i) = self.results().get(at) {
                    self.run(self.library[i].0.clone(), String::new())
                }
            }
            _ => {}
        }
    }
    pub(crate) fn run(&self, action: String, input: String) {
        self.app.update(move |s, _| s.run(&action, &input))
    }
    /// Languages matching the search, plus the typed name itself when it is not listed.
    fn choices(&self) -> Vec<String> {
        let typed = self.input.text.trim();
        let mut out = wheelai_core::languages(typed, &self.recent);
        if !typed.is_empty()
            && wheelai_core::language(typed)
            && !out.iter().any(|l| l.eq_ignore_ascii_case(typed))
        {
            out.push(typed.to_string())
        }
        out
    }
    /// Starts a search for `text`, with its best match highlighted: a highlight moved in an
    /// earlier search, or in the other list, never carries over.
    pub(crate) fn search_for(&mut self, text: &str) {
        self.input = TextEdit::new(text);
        self.pick = Default::default()
    }
    /// The highlight resets to the best match whenever the search changes.
    pub(crate) fn picked(&self) -> usize {
        if self.pick.1 == self.input.text {
            self.pick.0
        } else {
            0
        }
    }
    fn step(&mut self, down: bool) {
        let n = match self.mode {
            Mode::Search => self.results().len(),
            _ => self.choices().len(),
        };
        if n == 0 {
            return;
        }
        let at = self.picked();
        let at = if down {
            (at + 1).min(n - 1)
        } else {
            at.saturating_sub(1)
        };
        self.pick = (at, self.input.text.clone())
    }
    /// Moves the highlight and keeps it in view.
    fn go(&mut self, down: bool, tx: &mut Tx) {
        self.step(down);
        if matches!(self.mode, Mode::Search) {
            self.show_pick(tx)
        }
    }
    pub fn cancel(&self) {
        self.app.update(|s, _| s.cancel())
    }
}
/// The place a step key moves the pick to from `at` of `n`. → ↓ and Tab go on, clockwise round
/// the wheel and down the list; ← ↑ and Shift-Tab go back. Either way it keeps going round, past
/// the first place to the last and on, so one key reaches every place.
fn around(e: &KeyEvent, at: usize, n: usize) -> usize {
    let n = n.max(1);
    let back = matches!(e.key, Key::Left | Key::Up) || e.key == Key::Tab && e.mods.shift;
    if back { (at + n - 1) % n } else { (at + 1) % n }
}
/// Whether a key closes a message the wheel shortcut opened. It holds the keyboard so Return or
/// a digit can't reach the app behind it and type over the selection, so any key closes it,
/// except the shortcut itself repeating while held and Tab, which reaches its button.
fn closes_note(e: &KeyEvent) -> bool {
    let held = e.mods.cmd || e.mods.ctrl || e.mods.alt || e.mods.logo;
    match &e.key {
        Key::Modifier { .. } | Key::Command(_) | Key::Function(_) | Key::Tab => false,
        Key::Text(t) => !held && !t.trim().is_empty(),
        _ => !held,
    }
}
/// The text a key types into Search from the wheel: a plain letter, digit or sign, with no
/// command key held. Digits that name a place run it instead.
fn typed(e: &KeyEvent) -> Option<&str> {
    let held = e.mods.cmd || e.mods.ctrl || e.mods.alt || e.mods.logo;
    match &e.key {
        Key::Text(t) if !held && !t.trim().is_empty() && !t.chars().any(char::is_control) => {
            Some(t)
        }
        _ => None,
    }
}
pub fn key(p: &mut Panel, e: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(p.mode, Mode::Message(..)) {
        if e.key == Key::Tab {
            return false;
        }
        if e.key == Key::Escape || closes_note(e) {
            p.cancel()
        }
        return true;
    }
    let wheel = matches!(p.mode, Mode::Wheel);
    let picking = matches!(p.mode, Mode::Input(_) | Mode::Search);
    let n = p.places();
    match &e.key {
        Key::Escape => p.cancel(),
        Key::Enter if picking => p.submit(),
        Key::Down if picking => p.go(true, tx),
        Key::Up if picking => p.go(false, tx),
        Key::Enter if wheel => p.choose(p.at, tx),
        Key::Right | Key::Down | Key::Left | Key::Up | Key::Tab if wheel => {
            p.select(around(e, p.at, n))
        }
        Key::Text(t) if wheel => match t.parse::<usize>() {
            Ok(k @ 1..=9) if k <= n => {
                p.select(k - 1);
                p.choose(k - 1, tx)
            }
            Ok(_) => {}
            // Typing on the wheel searches, starting with that key.
            Err(_) => match typed(e) {
                Some(t) => {
                    let t = t.to_string();
                    p.open_search(&t, tx)
                }
                None => return false,
            },
        },
        _ => return false,
    }
    true
}

/// Return, the arrows and Esc in the language search and Search, taken before the field edits
/// with them.
pub(crate) fn picker_key(p: &mut Panel, e: &PhysicalInput, tx: &mut Tx) -> bool {
    let PhysicalInput::Key { key, pressed, .. } = e else {
        return false;
    };
    match key {
        _ if !*pressed => {
            return matches!(
                key,
                Code::ArrowUp | Code::ArrowDown | Code::Enter | Code::NumpadEnter | Code::Escape
            );
        }
        Code::ArrowDown => p.go(true, tx),
        Code::ArrowUp => p.go(false, tx),
        Code::Enter | Code::NumpadEnter => p.submit(),
        Code::Escape => p.cancel(),
        _ => return false,
    }
    true
}

/// The frosted surface every overlay shape sits on. `.hit()` makes it take clicks: the overlay
/// uses `OverlayInput::Regions`, so anything not marked lets clicks through to the app beneath.
pub fn glass(p: Paint, e: El) -> El {
    let tint = if p.solid {
        1.
    } else if p.dark {
        0.78
    } else {
        0.82
    };
    e.hit()
        .system_material(SystemMaterial::Popover)
        .fill(p.t.bg.alpha(tint))
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
}
/// Add's and Search's names, as the wheel and the list say them.
const ADD: &str = "Add an action";
const SEARCH_NAME: &str = "Search actions";
/// A small Orbit beside a list or a field, looking towards it.
pub(crate) fn guide(size: f32, look: f32) -> El {
    orbit(size, Mood::Idle).gaze(look).el().a11y_hidden()
}
pub(crate) fn hint(p: Paint, words: &str) -> El {
    text(words).font(KEY).color(p.t.text_secondary)
}
/// The field above a list, with Orbit looking down at it: it narrows the list, and Return takes
/// the highlighted row.
pub(crate) fn picker(panel: &Panel, p: Paint, key: &'static str, name: &str) -> El {
    let input = text_input(&panel.input, BODY)
        .key(key)
        .label(name.to_string())
        .placeholder(format!("{name}…"), p.t.text_secondary)
        .color(p.t.text)
        .grow(1.)
        .single_line()
        .on_edit(|p: &mut Panel| &mut p.input)
        // macOS gives Return and the arrows to a focused field as editing commands, so the
        // picker takes them here, before the field does.
        .on_physical_input(picker_key)
        .on_submit(|p: &mut Panel, _: &mut Tx| p.submit());
    row()
        .h(36.)
        .px(10.)
        .gap(8.)
        .center_y()
        .child(guide(26., std::f32::consts::PI))
        .child(input)
}
/// How many languages show at once; the list scrolls with the highlight.
const SHOWN: usize = 6;
/// Translate: search a language, or take the last one with Return.
fn languages(panel: &Panel, p: Paint) -> El {
    let search = picker(panel, p, "instruction", "Translate to");
    let choices = panel.choices();
    let at = panel.picked().min(choices.len().saturating_sub(1));
    let first = at.saturating_sub(SHOWN - 1);
    let mut rows = col().gap(2.);
    for (i, lang) in choices.iter().enumerate().skip(first).take(SHOWN) {
        let listed = wheelai_core::native(lang);
        let recent = panel.recent.iter().any(|r| r == lang);
        let name = lang.clone();
        let mut r = row()
            .key(format!("lang-{lang}"))
            .role("button")
            .label(format!("Translate to {lang}"))
            .focusable(true)
            .h(32.)
            .px(10.)
            .gap(8.)
            .radius(8.)
            .center_y()
            .hover_fill(p.t.control_track)
            .press_scale(0.98)
            .on_press(move |p: &mut Panel| p.run("translate".into(), name.clone()))
            .child(
                text(if listed.is_some() {
                    lang.clone()
                } else {
                    format!("Translate to “{lang}”")
                })
                .font(MEDIUM)
                .color(p.t.text)
                .a11y_hidden(),
            )
            .child(el().grow(1.));
        if let Some(native) = listed.filter(|n| n != lang) {
            r = r.child(
                text(native)
                    .font(SMALL)
                    .color(p.t.text_secondary)
                    .a11y_hidden(),
            )
        }
        if recent && panel.input.text.trim().is_empty() {
            r = r.child(icon(&CLOCK, 12.).color(p.t.text_secondary))
        }
        rows = rows.child(p.at_row(r, i == at))
    }
    if choices.is_empty() {
        rows = rows.child(
            row()
                .h(32.)
                .px(10.)
                .center_y()
                .child(hint(p, "No language matches")),
        )
    }
    glass(p, col())
        .key("prompt")
        .w(300.)
        .gap(4.)
        .padding(6.)
        .radius(14.)
        .transition(pop())
        .child(search)
        .child(rows)
        .child(
            row()
                .px(10.)
                .pt(4.)
                .pb(2.)
                .child(hint(p, crate::os::LIST_HINT)),
        )
}
pub fn view(panel: &Panel, cx: &mut Cx<Panel>) -> El {
    crate::mascot::settle(cx);
    let p = ui::for_system(ui::paint(&panel.appearance, cx.system_dark()), cx);
    let content = match &panel.mode {
        Mode::Wheel if panel.list => crate::panel_wheel::list(panel, p),
        Mode::Wheel => crate::panel_wheel::radial(panel, p),
        Mode::Input(_) => languages(panel, p),
        Mode::Search => crate::panel_search::view(panel, p),
        Mode::Floating => glass(p, row())
            .key("floating")
            .gap(2.)
            .padding(4.)
            .radius(21.)
            .center_y()
            .transition(pop())
            .child(
                orbit(34., Mood::Idle)
                    .el()
                    .role("button")
                    .label("Open WheelAI")
                    .focusable(true)
                    .hover_scale(1.1)
                    .press_scale(0.9)
                    .help("Open the action wheel")
                    .on_press(|p: &mut Panel| p.app.update(|s, _| s.press_button())),
            )
            .child(tool(p, &CLOSE, "Hide", |p: &mut Panel| {
                p.app.update(|s, _| s.dismiss_button())
            })),
        Mode::Gone => el(),
        _ if panel.away => el(),
        _ => crate::bubble::slide(panel.edge, crate::bubble::hold(status::capsule(panel, p))),
    };
    col().w_full().h_full().center().child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_search_starts_at_its_best_match() {
        let spec = rune::AppSpec::new("Test", (1., 1.), State::new, crate::views::view);
        let app = rune::App::new(spec);
        let mut p = Panel::new(app.handle(), Mode::Input("translate".into()));
        p.recent = vec!["Tamil".into(), "Spanish".into()];
        p.step(true);
        p.step(true);
        assert_eq!(p.picked(), 2);
        // Typing highlights the best match again.
        p.input = TextEdit::new("fr");
        assert_eq!(p.picked(), 0);
        p.input = TextEdit::new("");
        assert_eq!(p.picked(), 2);
        // Opened again, or as Search, it starts from the top.
        p.search_for("");
        assert_eq!(p.picked(), 0);
        assert_eq!(p.choices()[p.picked()], "Tamil");
    }
    #[test]
    fn every_step_key_goes_all_the_way_round() {
        let press = |key, shift| KeyEvent {
            key,
            mods: rune::Mods {
                shift,
                ..rune::Mods::NONE
            },
        };
        for n in [3, 7, 9] {
            for (key, shift, on) in [
                (Key::Right, false, true),
                (Key::Down, false, true),
                (Key::Tab, false, true),
                (Key::Left, false, false),
                (Key::Up, false, false),
                (Key::Tab, true, false),
            ] {
                // Pressed n times from the top, a key visits every place once and comes back,
                // never stopping at a side.
                let (mut at, mut seen) = (0, vec![]);
                for _ in 0..n {
                    let next = around(&press(key.clone(), shift), at, n);
                    assert_eq!(next, if on { (at + 1) % n } else { (at + n - 1) % n });
                    at = next;
                    seen.push(at);
                }
                assert_eq!(at, 0, "{key:?} {n}");
                seen.sort();
                assert_eq!(seen, (0..n).collect::<Vec<_>>(), "{key:?} {n}");
            }
        }
    }
    #[test]
    fn typing_on_the_wheel_searches_but_shortcuts_dont() {
        let with = |t: &str, mods| KeyEvent {
            key: Key::Text(t.into()),
            mods,
        };
        assert_eq!(typed(&with("r", rune::Mods::NONE)), Some("r"));
        assert_eq!(typed(&with("É", rune::Mods::NONE)), Some("É"));
        let cmd = rune::Mods {
            cmd: true,
            ..rune::Mods::NONE
        };
        let ctrl = rune::Mods {
            ctrl: true,
            ..rune::Mods::NONE
        };
        // ⌘C, the wheel shortcut's Space, a bare Space and arrows type nothing.
        assert_eq!(typed(&with("c", cmd)), None);
        assert_eq!(typed(&with(" ", ctrl)), None);
        assert_eq!(typed(&with(" ", rune::Mods::NONE)), None);
        assert_eq!(
            typed(&KeyEvent {
                key: Key::Left,
                mods: rune::Mods::NONE
            }),
            None
        );
    }
    #[test]
    fn any_deliberate_key_closes_a_wheel_message() {
        let plain = |key| KeyEvent {
            key,
            mods: rune::Mods::NONE,
        };
        let ctrl = rune::Mods {
            ctrl: true,
            cmd: true,
            ..rune::Mods::NONE
        };
        assert!(closes_note(&plain(Key::Enter)));
        assert!(closes_note(&plain(Key::Text("1".into()))));
        assert!(closes_note(&plain(Key::Down)));
        // The shortcut repeating while held, or its Space after the modifier is let go.
        assert!(!closes_note(&KeyEvent {
            key: Key::Text(" ".into()),
            mods: ctrl
        }));
        assert!(!closes_note(&plain(Key::Text(" ".into()))));
        assert!(!closes_note(&plain(Key::Command('r'))));
        assert!(!closes_note(&KeyEvent {
            key: Key::Enter,
            mods: ctrl
        }));
    }
}
