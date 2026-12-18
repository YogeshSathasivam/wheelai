//! The floating overlay: the action wheel, its list form, the instruction prompt and status.
use super::*;
use crate::ui::{self, *};
use rune::{
    Color, Cx, El, Icon, Key, KeyEvent, Spring, SpringPair, SystemMaterial, Transition, Tx, col,
    el, icon, row, text, text_input,
};
use std::f32::consts::FRAC_PI_4;

pub enum Mode {
    Floating,
    Wheel,
    Input(String),
    Busy(String),
    Done,
    /// The field is read-only: the result, to copy.
    Copy(String),
    /// The app did not take the edit: why, and the result to copy.
    Failed(String, String),
    Copied,
    Message(String),
}
pub struct Panel {
    app: AppHandle<State>,
    pub mode: Mode,
    pub input: TextEdit,
    pub actions: Vec<(String, String)>,
    pub at: usize,
    /// The highlight's angle, unwrapped so it always takes the short way round.
    pub turn: f32,
    pub list: bool,
    pub appearance: String,
}
impl Panel {
    pub fn new(app: AppHandle<State>) -> Self {
        let panel = Self {
            app,
            mode: Mode::Floating,
            input: TextEdit::new(""),
            actions: vec![],
            at: 0,
            turn: 0.,
            list: false,
            appearance: "System".into(),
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
        self.list = mode == "list";
        self.select(1);
        self.mode = match mode.as_str() {
            "wheel" | "list" => Mode::Wheel,
            "input" => Mode::Input("translate".into()),
            "busy" => Mode::Busy("Rephrase".into()),
            "done" => Mode::Done,
            "copy" => Mode::Copy("Sample result".into()),
            "failed" => Mode::Failed(
                "This app didn't take the edit".into(),
                "Sample result".into(),
            ),
            "message" => Mode::Message("Select some text first".into()),
            _ => Mode::Floating,
        };
        self
    }
    fn select(&mut self, i: usize) {
        let step = (i as i32 - self.at as i32).rem_euclid(8);
        let step = if step > 4 { step - 8 } else { step };
        self.turn += step as f32 * FRAC_PI_4;
        self.at = i
    }
    fn choose(&self, i: usize) {
        if let Some((id, _)) = self.actions.get(i) {
            let id = id.clone();
            self.app.update(move |s, _| s.run(&id, ""))
        }
    }
    fn submit(&self) {
        if let Mode::Input(id) = &self.mode {
            let action = id.clone();
            let input = self.input.text.clone();
            self.app.update(move |s, _| s.run(&action, &input))
        }
    }
    fn cancel(&self) {
        self.app.update(|s, _| s.cancel())
    }
}
pub fn key(p: &mut Panel, e: &KeyEvent, _: &mut Tx) -> bool {
    let wheel = matches!(p.mode, Mode::Wheel);
    let n = p.actions.len().max(1);
    match &e.key {
        Key::Escape => p.cancel(),
        Key::Enter if matches!(p.mode, Mode::Input(_)) => p.submit(),
        Key::Enter if wheel => p.choose(p.at),
        Key::Right | Key::Down if wheel => p.select((p.at + 1) % n),
        Key::Left | Key::Up if wheel => p.select((p.at + n - 1) % n),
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

const DISC: f32 = 300.;
const RADIUS: f32 = 104.;
const SLOT: f32 = 50.;
const HUB: f32 = 112.;
/// How the highlight travels round the ring.
const TRAVEL: Spring = Spring::new(0.3, 0.1);

/// The frosted surface every overlay shape sits on.
fn glass(p: Paint, e: El) -> El {
    e.system_material(SystemMaterial::Popover)
        .fill(p.t.bg.alpha(if p.dark { 0.78 } else { 0.82 }))
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
}
fn slot(i: usize) -> (f32, f32) {
    let a = FRAC_PI_4 * i as f32;
    (a.sin(), -a.cos())
}
fn radial(panel: &Panel, p: Paint) -> El {
    let c = DISC / 2.;
    let mut disc = glass(p, el())
        .key("disc")
        .role("menu")
        .label("WheelAI actions")
        .size(DISC, DISC)
        .radius(c)
        .transition(
            Transition::scale(0.86)
                .combined(Transition::opacity())
                .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
        .child(
            // A full-size arm turned to the selection; its circle rides the ring.
            el().key("arm")
                .absolute(0., 0.)
                .size(DISC, DISC)
                .rotate(panel.turn)
                .rotate_motion(TRAVEL)
                .a11y_hidden()
                .child(
                    el().absolute(c - SLOT / 2., c - RADIUS - SLOT / 2.)
                        .size(SLOT, SLOT)
                        .radius(SLOT / 2.)
                        .fill(p.t.text.alpha(if p.dark { 0.14 } else { 0.08 })),
                ),
        );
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
                .press_scale(0.9)
                .on_hover(move |p: &mut Panel| p.select(i))
                .on_press(move |p: &mut Panel| p.choose(i))
                .transition(
                    Transition::offset(-x * 26., -y * 26.)
                        .combined(Transition::opacity())
                        .combined(Transition::scale(0.6))
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                )
                .enter_delay(0.02 + 0.014 * i as f32)
                .child(icon(action_icon(id), 20.).color(if on {
                    p.t.text
                } else {
                    p.t.text_secondary
                })),
        );
    }
    let name = panel
        .actions
        .get(panel.at)
        .map(|a| a.1.clone())
        .unwrap_or_default();
    let hub = col()
        .key("hub")
        .absolute(c - HUB / 2., c - HUB / 2.)
        .size(HUB, HUB)
        .radius(HUB / 2.)
        .center()
        .gap(3.)
        .border(1., p.t.card_border)
        .child(
            text(name.clone())
                .key(format!("name-{name}"))
                .font(MEDIUM)
                .color(p.t.text)
                .max_w(HUB - 16.)
                .truncate()
                .transition(
                    Transition::offset(0., 4.)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                ),
        )
        .child(text("esc to close").font(KEY).color(p.t.text_secondary));
    disc.child(hub)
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
        .transition(pop());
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
                .on_hover(move |p: &mut Panel| p.select(i))
                .on_press(move |p: &mut Panel| p.choose(i))
                .child(icon(action_icon(id), 15.).color(if on {
                    p.t.text
                } else {
                    p.t.text_secondary
                }))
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
/// A compact status capsule: a mark, a few words and at most one action.
fn pill(p: Paint, key: &str, mark: El, words: &str, action: Option<El>) -> El {
    let mut r = glass(p, row())
        .key(key)
        .role("status")
        .h(42.)
        .pl(14.)
        .pr(if action.is_some() { 6. } else { 16. })
        .gap(10.)
        .radius(21.)
        .center_y()
        .transition(pop())
        .child(mark)
        .child(label(p, words).max_w(260.).truncate());
    if let Some(a) = action {
        r = r.child(a)
    }
    r
}
fn mark(i: &'static Icon, c: Color) -> El {
    icon(i, 16.).color(c).transition(
        Transition::scale(0.4)
            .combined(Transition::opacity())
            .springs(SpringPair::new(Spring::new(0.4, 0.3), LEAVE)),
    )
}
fn small<M>(p: Paint, name: &str, f: impl rune::IntoPressHandler<M>) -> El {
    button(p, name, f).h(30.).radius(15.)
}
/// Copies the result from the overlay itself, which is on screen whenever this button is, and
/// says whether the clipboard took it.
fn copy(p: Paint, result: &str) -> El {
    let result = result.to_string();
    small(p, "Copy result", move |_: &mut Panel, tx: &mut Tx| {
        tx.copy_then(result.clone(), |p: &mut Panel, done, _| {
            let ok = done.is_ok();
            p.app.update(move |s, _| s.copied(ok))
        })
    })
}
fn prompt(panel: &Panel, p: Paint, action: &str) -> El {
    let translate = action == "translate";
    let field = text_input(&panel.input, BODY)
        .key("instruction")
        .label(if translate { "Language" } else { "Instruction" })
        .placeholder(
            if translate {
                "Language"
            } else {
                "Describe the change"
            },
            p.t.text_secondary,
        )
        .color(p.t.text)
        .min_h(32.)
        .padding(8.)
        .radius(8.)
        .fill(p.t.control_track)
        .focus_border(p.accent)
        .on_edit(|p: &mut Panel| &mut p.input);
    let mut card = glass(p, col())
        .key("prompt")
        .w(300.)
        .gap(10.)
        .padding(12.)
        .radius(14.)
        .transition(pop())
        .child(
            text(if translate {
                "Translate into"
            } else {
                "Rewrite with your own instruction"
            })
            .font(MEDIUM)
            .color(p.t.text),
        )
        .child(field);
    if translate {
        let query = panel.input.text.trim().to_lowercase();
        let mut chips = row().gap(4.).flex_wrap();
        for language in ai::LANGUAGES
            .iter()
            .copied()
            .filter(|l| l.to_lowercase().starts_with(&query))
            .take(6)
        {
            chips = chips.child(
                row()
                    .key(language)
                    .role("button")
                    .label(language)
                    .focusable(true)
                    .h(24.)
                    .px(9.)
                    .radius(12.)
                    .center()
                    .hover_fill(p.t.control_track)
                    .press_scale(0.94)
                    .on_press(move |p: &mut Panel| {
                        p.input = TextEdit::new(language);
                        p.submit()
                    })
                    .child(
                        text(language)
                            .font(SMALL)
                            .color(p.t.text_secondary)
                            .a11y_hidden(),
                    ),
            )
        }
        card = card.child(chips)
    }
    card.child(
        row()
            .center_y()
            .justify_between()
            .child(
                text("return to run · esc to cancel")
                    .font(KEY)
                    .color(p.t.text_secondary),
            )
            .child(primary(p, "Run", |p: &mut Panel| p.submit())),
    )
}
pub fn view(panel: &Panel, cx: &mut Cx<Panel>) -> El {
    let p = ui::paint(&panel.appearance, cx.system_dark());
    let content = match &panel.mode {
        Mode::Wheel if panel.list => list(panel, p),
        Mode::Wheel => radial(panel, p),
        Mode::Input(action) => prompt(panel, p, action),
        Mode::Floating => glass(p, row())
            .key("floating")
            .gap(0.)
            .padding(3.)
            .radius(19.)
            .center_y()
            .transition(pop())
            .child(
                el().size(32., 32.)
                    .radius(16.)
                    .center()
                    .role("button")
                    .label("Open WheelAI")
                    .focusable(true)
                    .hover_fill(p.t.control_track)
                    .press_scale(0.9)
                    .help("Open the action wheel")
                    .on_press(|p: &mut Panel| p.app.update(|s, _| s.activate("wheel")))
                    .child(icon(&WHEEL, 18.).color(p.t.text)),
            )
            .child(tool(p, &CLOSE, "Hide", |p: &mut Panel| {
                p.app.update(|s, _| s.dismiss_button())
            })),
        Mode::Busy(name) => pill(
            p,
            "busy",
            spinner(p, 16.),
            &format!("{name}…"),
            Some(small(p, "Cancel", |p: &mut Panel| p.cancel())),
        ),
        Mode::Done => pill(
            p,
            "done",
            mark(&CHECK, p.good),
            "Replaced",
            Some(small(p, "Undo", |p: &mut Panel| {
                p.app.update(|s, _| s.restore())
            })),
        ),
        Mode::Copy(result) => pill(
            p,
            "copy",
            mark(&INFO, p.t.text_secondary),
            "This field can't be edited",
            Some(copy(p, result)),
        ),
        Mode::Failed(m, result) => {
            pill(p, "failed", mark(&ALERT, p.warn), m, Some(copy(p, result)))
        }
        Mode::Copied => pill(
            p,
            "copied",
            mark(&CHECK, p.good),
            "Copied. Paste it with ⌘V.",
            None,
        ),
        Mode::Message(m) => pill(p, "message", mark(&ALERT, p.warn), m, None),
    };
    col().w_full().h_full().center().child(content)
}
