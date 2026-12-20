//! The floating overlay: the action wheel, its list form, the instruction prompt and status.
use super::*;
use crate::mascot::{Cheer, Mood, orbit, turn_to};
use crate::status::{self, Fix, undo_track};
use crate::ui::{self, *};
use rune::{
    Color, Cx, El, Haptic, ImpactStrength, Key, KeyEvent, PhysicalInput, PhysicalKeyCode as Code,
    Spring, SpringPair, SystemMaterial, Transition, Tween, Tx, TxHandler, col, el, icon, oklch,
    oklcha, row, text, text_input,
};
use std::f32::consts::FRAC_PI_4;

pub enum Mode {
    Floating,
    Wheel,
    Input(String),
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
}
pub struct Panel {
    pub app: AppHandle<State>,
    pub mode: Mode,
    pub input: TextEdit,
    pub actions: Vec<(String, String)>,
    /// A line on what each action does, shown under its name on the wheel.
    pub blurbs: Vec<String>,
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
    /// How much of the Undo time is left, drained by the renderer.
    pub undo: Option<Tween<[f32; 2]>>,
    /// The seconds of Undo left, on its button; `State::tick` counts them down.
    pub undo_left: Option<rune::LiveText>,
}
impl Panel {
    pub fn new(app: AppHandle<State>) -> Self {
        let panel = Self {
            app,
            mode: Mode::Floating,
            input: TextEdit::new(""),
            actions: vec![],
            blurbs: vec![],
            phase: 0,
            own: vec![],
            at: 0,
            turn: 0.,
            list: false,
            appearance: "System".into(),
            recent: vec![],
            pick: (0, String::new()),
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
        self.actions = p.wheel.iter().map(|id| (id.clone(), p.name(id))).collect();
        self.blurbs = p
            .wheel
            .iter()
            .map(|id| crate::reaction::blurb(id, "", None))
            .collect();
        self.list = mode == "list";
        self.recent = vec!["Tamil".into(), "Spanish".into()];
        self.select(1);
        self.mode = match mode.as_str() {
            "wheel" | "list" => Mode::Wheel,
            "input" => Mode::Input("translate".into()),
            "prompt" => Mode::Input("custom".into()),
            "busy" | "busy-long" => {
                self.phase = if mode == "busy" { 0 } else { 3 };
                Mode::Busy("shorten".into(), "Shorten".into())
            }
            "done" | "done-fix" | "done-friendly" => {
                self.undo = Some(undo_track(8));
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
            "fix" => Mode::Message("Install the Codex CLI".into(), Fix::of("Install the Codex")),
            _ => Mode::Floating,
        };
        self
    }
    fn select(&mut self, i: usize) {
        self.turn = turn_to(self.turn, i);
        self.at = i
    }
    /// Picks `i` under the pointer, with a trackpad tick when the pick moves.
    fn hover(i: usize) -> TxHandler {
        TxHandler::new(move |p: &mut Panel, tx: &mut Tx| {
            if p.at != i {
                p.select(i);
                tx.haptic(Haptic::Selection)
            }
        })
    }
    /// Runs `i` from a click, with a firmer tick as it's chosen.
    fn press(i: usize) -> impl Fn(&mut Panel, &mut Tx) {
        move |p: &mut Panel, tx: &mut Tx| {
            tx.haptic(Haptic::Impact(ImpactStrength::Light));
            p.choose(i)
        }
    }
    /// Moves the pick one wedge round the ring towards an arrow's side of the wheel: 0 is the
    /// top, 2 the right, 4 the bottom and 6 the left. From the opposite side it goes clockwise.
    fn toward(&mut self, side: usize) {
        let n = self.actions.len();
        if n != 8 {
            return self.select((self.at + 1) % n.max(1));
        }
        self.select(step_toward(self.at, side))
    }
    fn choose(&self, i: usize) {
        if let Some((id, _)) = self.actions.get(i) {
            let id = id.clone();
            self.app.update(move |s, _| s.run(&id, ""))
        }
    }
    fn submit(&self) {
        if let Mode::Input(id) = &self.mode {
            let input = if id == "translate" {
                match self.choices().get(self.picked()) {
                    Some(l) => l.clone(),
                    None => return,
                }
            } else {
                self.input.text.clone()
            };
            self.run(id.clone(), input)
        }
    }
    fn run(&self, action: String, input: String) {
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
    /// The highlight resets to the best match whenever the search changes.
    fn picked(&self) -> usize {
        if self.pick.1 == self.input.text {
            self.pick.0
        } else {
            0
        }
    }
    fn step(&mut self, down: bool) {
        let n = self.choices().len();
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
    pub fn cancel(&self) {
        self.app.update(|s, _| s.cancel())
    }
}
/// The wedge one step from `at` round the ring towards `side`, or `at` when it is that side.
fn step_toward(at: usize, side: usize) -> usize {
    match (side as i32 - at as i32).rem_euclid(8) {
        0 => at,
        1..=4 => (at + 1) % 8,
        _ => (at + 7) % 8,
    }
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
pub fn key(p: &mut Panel, e: &KeyEvent, _: &mut Tx) -> bool {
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
    let (list, radial) = (wheel && p.list, wheel && !p.list);
    let picking = matches!(&p.mode, Mode::Input(id) if id == "translate");
    let n = p.actions.len().max(1);
    match &e.key {
        Key::Escape => p.cancel(),
        Key::Enter if matches!(p.mode, Mode::Input(_)) => p.submit(),
        Key::Down if picking => p.step(true),
        Key::Up if picking => p.step(false),
        Key::Enter if wheel => p.choose(p.at),
        // In the list the arrows step through it; on the wheel they pull towards their side.
        Key::Right | Key::Down if list => p.select((p.at + 1) % n),
        Key::Left | Key::Up if list => p.select((p.at + n - 1) % n),
        Key::Up if radial => p.toward(0),
        Key::Right if radial => p.toward(2),
        Key::Down if radial => p.toward(4),
        Key::Left if radial => p.toward(6),
        Key::Tab if radial => p.select((p.at + 1) % n),
        Key::Text(t) if wheel => match t.parse::<usize>() {
            Ok(k @ 1..=8) if k <= n => {
                p.select(k - 1);
                p.choose(k - 1)
            }
            _ => return false,
        },
        _ => return false,
    }
    true
}

/// Return, the arrows and Esc in the language search, taken before the field edits with them.
fn picker_key(p: &mut Panel, e: &PhysicalInput, _: &mut Tx) -> bool {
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
        Code::ArrowDown => p.step(true),
        Code::ArrowUp => p.step(false),
        Code::Enter | Code::NumpadEnter => p.submit(),
        Code::Escape => p.cancel(),
        _ => return false,
    }
    true
}

const DISC: f32 = 300.;
/// Orbit is drawn a little larger than the plate, so its wedges reach near the rim.
const ART: f32 = 330.;
/// The wedges' centres: 65 units of Orbit's 200, at this size.
const RADIUS: f32 = 107.;
const SLOT: f32 = 52.;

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
fn slot(i: usize) -> (f32, f32) {
    let a = FRAC_PI_4 * i as f32;
    (a.sin(), -a.cos())
}
/// The wheel is Orbit itself, on its ink plate: each wedge holds an action, the coral wedge is
/// the one picked, and Orbit's eyes follow it round.
fn radial(panel: &Panel, p: Paint) -> El {
    let c = DISC / 2.;
    let mut disc = el()
        .key("disc")
        .role("menu")
        .label("WheelAI actions")
        .size(DISC, DISC)
        .radius(c)
        .hit()
        .system_material(SystemMaterial::Popover)
        .fill(oklch(0.29, 0.042, 224.).alpha(if p.solid { 1. } else { 0.97 }))
        .border(
            1.,
            if p.solid {
                p.t.card_border
            } else {
                oklcha(1., 0., 0., 0.1)
            },
        )
        .shadow(16., 40., p.t.shadow)
        .transition(
            Transition::scale(0.86)
                .combined(Transition::opacity())
                .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
        .child(
            orbit(ART, Mood::Idle)
                .bare()
                .bloom()
                .turn(panel.turn)
                .gaze(FRAC_PI_4 * panel.at as f32)
                .nudge(panel.at)
                .el()
                .key("orbit")
                .absolute(c - ART / 2., c - ART / 2.)
                .a11y_hidden(),
        );
    let ink = oklch(0.29, 0.042, 224.);
    for (i, (id, name)) in panel.actions.iter().enumerate() {
        let (x, y) = slot(i);
        let on = panel.at == i;
        disc = disc.child(
            el().key(format!("slot-{i}"))
                .role("menuitem")
                .label(name.clone())
                .focusable(true)
                .absolute(c + x * RADIUS - SLOT / 2., c + y * RADIUS - SLOT / 2.)
                .size(SLOT, SLOT)
                .radius(SLOT / 2.)
                .center()
                .press_scale(0.88)
                .on_hover_handler(Panel::hover(i))
                .on_press(Panel::press(i))
                .transition(
                    Transition::offset(-x * 30., -y * 30.)
                        .combined(Transition::opacity())
                        .combined(Transition::scale(0.4))
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                )
                .enter_delay(0.06 + 0.022 * i as f32)
                .child(
                    // Flies into the busy capsule's badge once chosen.
                    icon(action_icon(id, &panel.own), 21.)
                        .key("icon")
                        .matched(format!("act-{id}"))
                        .color(ink)
                        .scale(if on { 1.16 } else { 1. })
                        .scale_motion(Spring::new(0.3, 0.3)),
                )
                .child(
                    // Its number, beside the icon, so a pick by key needs no pointer.
                    text((i + 1).to_string())
                        .key("num")
                        .font(KEY)
                        .color(ink.alpha(0.75))
                        .absolute(SLOT / 2. + 13., SLOT / 2. - 7.)
                        .a11y_hidden(),
                ),
        );
    }
    let name = panel
        .actions
        .get(panel.at)
        .map(|a| a.1.clone())
        .unwrap_or_default();
    let blurb = panel.blurbs.get(panel.at).cloned().unwrap_or_default();
    // The picked action's name and what it does, on a tag under the wheel, so the pointer stays
    // at its centre.
    let tag = glass(p, col())
        .key("tag")
        .px(16.)
        .py(6.)
        .gap(1.)
        .radius(14.)
        .items_center()
        .transition(
            Transition::offset(0., -10.)
                .combined(Transition::opacity())
                .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
        .enter_delay(0.12)
        .child(
            text(name.clone())
                .key(format!("name-{name}"))
                .font(MEDIUM)
                .color(p.t.text)
                .max_w(220.)
                .truncate()
                .transition(
                    Transition::offset(0., 5.)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                ),
        );
    let tag = if blurb.is_empty() {
        tag
    } else {
        tag.child(
            text(blurb.clone())
                .key(format!("blurb-{name}"))
                .font(SMALL)
                .color(p.t.text_secondary)
                .max_w(240.)
                .truncate()
                .transition(
                    Transition::offset(0., 4.)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                )
                .enter_delay(0.03),
        )
    };
    el().size(DISC, DISC).child(disc).child(
        row()
            .absolute(0., DISC + 12.)
            .w(DISC)
            .justify_center()
            .child(tag),
    )
}
fn list(panel: &Panel, p: Paint) -> El {
    let mut menu = glass(p, col())
        .key("list")
        .role("menu")
        .label("WheelAI actions")
        .w(232.)
        .padding(5.)
        .gap(1.)
        .radius(12.)
        .transition(pop())
        .child(
            row()
                .h(34.)
                .px(5.)
                .gap(9.)
                .center_y()
                .child(guide(26., std::f32::consts::PI))
                .child(hint(p, crate::os::WHEEL_HINT)),
        );
    for (i, (id, name)) in panel.actions.iter().enumerate() {
        let on = panel.at == i;
        menu = menu.child(
            row()
                .key(format!("slot-{i}"))
                .role("menuitem")
                .label(name.clone())
                .focusable(true)
                .h(32.)
                .px(10.)
                .gap(10.)
                .radius(7.)
                .center_y()
                .fill(if on {
                    p.t.text.alpha(if p.dark { 0.12 } else { 0.07 })
                } else {
                    Color::TRANSPARENT
                })
                .on_hover_handler(Panel::hover(i))
                .on_press(Panel::press(i))
                .child(
                    icon(action_icon(id, &panel.own), 15.)
                        .matched(format!("act-{id}"))
                        .color(if on { p.t.text } else { p.t.text_secondary }),
                )
                .child(label(p, name.clone()).grow(1.).truncate())
                .child(
                    text((i + 1).to_string())
                        .font(KEY)
                        .color(p.t.text_secondary),
                ),
        )
    }
    menu
}
fn prompt(panel: &Panel, p: Paint) -> El {
    // A text area: about three lines to start, growing to seven, then scrolling (its padding
    // counts as a line). Return runs it, as a chat box does; Shift-Return starts a new line.
    let field = text_input(&panel.input, BODY)
        .key("instruction")
        .label("Instruction")
        .placeholder(
            "Describe the change, like “make it sound excited” or “turn it into a haiku”",
            p.t.text_secondary,
        )
        .color(p.t.text)
        .px(10.)
        .py(8.)
        .on_edit(|p: &mut Panel| &mut p.input)
        .on_submit(|p: &mut Panel, _: &mut Tx| p.submit());
    let field = col()
        .key("instruction-box")
        .radius(10.)
        .clip_rounded(10.)
        .fill(p.t.control_track)
        .focus_within_ring(1.5, 0., p.accent)
        .child(rune::auto_grow(field, 4, 8));
    glass(p, col())
        .key("prompt")
        .w(340.)
        .gap(10.)
        .padding(12.)
        .radius(14.)
        .transition(pop())
        .child(
            row()
                .gap(10.)
                .center_y()
                .child(guide(30., std::f32::consts::PI))
                .child(
                    text("Rewrite with your own instruction")
                        .font(MEDIUM)
                        .color(p.t.text),
                ),
        )
        .child(field)
        .child(
            row()
                .center_y()
                .justify_between()
                .child(hint(p, crate::os::INPUT_HINT))
                .child(primary(p, "Run", |p: &mut Panel| p.submit())),
        )
}
/// A small Orbit beside a list or a field, looking towards it.
fn guide(size: f32, look: f32) -> El {
    orbit(size, Mood::Idle).gaze(look).el().a11y_hidden()
}
fn hint(p: Paint, words: &str) -> El {
    text(words).font(KEY).color(p.t.text_secondary)
}
/// How many languages show at once; the list scrolls with the highlight.
const SHOWN: usize = 6;
/// Translate: search a language, or take the last one with Return.
fn languages(panel: &Panel, p: Paint) -> El {
    let search = row()
        .h(36.)
        .px(10.)
        .gap(8.)
        .center_y()
        .child(guide(26., std::f32::consts::PI))
        .child(
            text_input(&panel.input, BODY)
                .key("instruction")
                .label("Translate to")
                .placeholder("Translate to…", p.t.text_secondary)
                .color(p.t.text)
                .grow(1.)
                .single_line()
                .on_edit(|p: &mut Panel| &mut p.input)
                // macOS gives Return and the arrows to a focused field as editing commands, so
                // the picker takes them here, before the field does.
                .on_physical_input(picker_key)
                .on_submit(|p: &mut Panel, _: &mut Tx| p.submit()),
        );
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
        if i == at {
            r = r.fill(p.t.control_track)
        }
        rows = rows.child(r)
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
        Mode::Wheel if panel.list => list(panel, p),
        Mode::Wheel => radial(panel, p),
        Mode::Input(action) if action == "translate" => languages(panel, p),
        Mode::Input(_) => prompt(panel, p),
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
                    .on_press(|p: &mut Panel| p.app.update(|s, _| s.activate("wheel"))),
            )
            .child(tool(p, &CLOSE, "Hide", |p: &mut Panel| {
                p.app.update(|s, _| s.dismiss_button())
            })),
        _ => status::capsule(panel, p),
    };
    col().w_full().h_full().center().child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrows_pull_the_pick_towards_their_side() {
        // Right from the top goes clockwise, Left anticlockwise; at the side it stays.
        assert_eq!(step_toward(0, 2), 1);
        assert_eq!(step_toward(1, 2), 2);
        assert_eq!(step_toward(2, 2), 2);
        assert_eq!(step_toward(0, 6), 7);
        // From the opposite side it goes clockwise.
        assert_eq!(step_toward(0, 4), 1);
        assert_eq!(step_toward(6, 2), 7);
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
