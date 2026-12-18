//! The floating overlay: the action wheel, its list form, prompts and status pills.
use super::*;
use crate::ui::{self, *};
use rune::{
    Color, Cx, El, Key, KeyEvent, SystemMaterial, Transition, Tx, col, el, icon, row, text,
    text_input,
    tok::{motion, type_},
};
pub enum Mode {
    Floating,
    Wheel,
    Input(String),
    Busy,
    Done,
    Recover,
    Message(String),
}
pub struct Panel {
    app: AppHandle<State>,
    pub mode: Mode,
    pub input: TextEdit,
    pub actions: Vec<(String, String)>,
    pub at: usize,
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
        self.at = 1;
        self.mode = match mode.as_str() {
            "wheel" | "list" => Mode::Wheel,
            "input" => Mode::Input("translate".into()),
            "busy" => Mode::Busy,
            "done" => Mode::Done,
            "recover" => Mode::Recover,
            "message" => Mode::Message(ai::BLOCKED.into()),
            _ => Mode::Floating,
        };
        self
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
        Key::Right | Key::Down if wheel => p.at = (p.at + 1) % n,
        Key::Left | Key::Up if wheel => p.at = (p.at + n - 1) % n,
        Key::Text(t)
            if wheel && matches!(t.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8") =>
        {
            let i = t.parse::<usize>().unwrap_or(1) - 1;
            p.at = i;
            p.choose(i)
        }
        _ => return false,
    }
    true
}

const DISC: f32 = 372.;
const RADIUS: f32 = 128.;
const ITEM: (f32, f32) = (88., 66.);
const TILE: f32 = 42.;
const HALO: f32 = 54.;

/// The frosted surface every overlay shape sits on.
fn glass(p: Paint, e: El) -> El {
    let rim = if p.dark {
        (Color::WHITE.alpha(0.16), Color::WHITE.alpha(0.03))
    } else {
        (Color::WHITE.alpha(0.9), Color::BLACK.alpha(0.08))
    };
    e.system_material(SystemMaterial::Glass)
        .fill(p.t.bg.alpha(if p.dark { 0.84 } else { 0.86 }))
        .border_gradient(1., rim.0, rim.1)
        .shadow(18., 44., p.t.shadow)
        .shadow(2., 6., p.t.shadow_soft)
}
fn slot(i: usize) -> (f32, f32) {
    let a = std::f32::consts::FRAC_PI_4 * i as f32;
    (DISC / 2. + a.sin() * RADIUS, DISC / 2. - a.cos() * RADIUS)
}
fn radial(panel: &Panel, p: Paint) -> El {
    let (hx, hy) = slot(panel.at);
    let mut disc = glass(p, el())
        .key("disc")
        .role("menu")
        .label("WheelAI actions")
        .size(DISC, DISC)
        .radius(DISC / 2.)
        .motion(motion::POP)
        .transition(pop())
        .child(
            el().key("track")
                .absolute(DISC / 2. - 84., DISC / 2. - 84.)
                .size(168., 168.)
                .radius(84.)
                .border(1., p.t.separator)
                .a11y_hidden(),
        )
        .child(
            el().key("halo")
                .absolute(hx - HALO / 2., hy - ITEM.1 / 2. + TILE / 2. - HALO / 2.)
                .size(HALO, HALO)
                .radius(HALO / 2.)
                .fill(p.accent)
                .linear_gradient(2.4, [(0., p.accent), (1., p.accent2)])
                .shadow(6., 18., p.accent.alpha(0.45))
                .lead(motion::LEAD, motion::POP)
                .a11y_hidden(),
        );
    for (i, (id, name)) in panel.actions.iter().enumerate() {
        let (x, y) = slot(i);
        let on = panel.at == i;
        disc = disc.child(
            col()
                .key(format!("slot-{i}"))
                .role("menuitem")
                .label(name.clone())
                .focusable(true)
                .absolute(x - ITEM.0 / 2., y - ITEM.1 / 2.)
                .size(ITEM.0, ITEM.1)
                .gap(5.)
                .items_center()
                .press_scale(0.92)
                .hover_scale(1.06)
                .on_hover(move |p: &mut Panel| p.at = i)
                .on_press(move |p: &mut Panel| p.choose(i))
                .transition(
                    Transition::scale(0.4)
                        .combined(Transition::opacity())
                        .springs(motion::pair::POP),
                )
                .enter_delay(0.03 + 0.022 * i as f32)
                .child(
                    el().size(TILE, TILE)
                        .radius(TILE / 2.)
                        .center()
                        .fill(if on {
                            Color::TRANSPARENT
                        } else {
                            p.t.control_track
                        })
                        .child(icon(action_icon(id), 19.).color(if on {
                            Color::WHITE
                        } else {
                            p.t.text
                        })),
                )
                .child(
                    text(name.clone())
                        .font(type_::LABEL)
                        .color(if on { p.t.text } else { p.t.text_secondary })
                        .max_w(ITEM.0)
                        .truncate()
                        .a11y_hidden(),
                ),
        );
    }
    let (id, name) = panel.actions.get(panel.at).cloned().unwrap_or_default();
    let hub = col()
        .key("hub")
        .absolute(DISC / 2. - 56., DISC / 2. - 56.)
        .size(112., 112.)
        .radius(56.)
        .center()
        .gap(4.)
        .fill(p.t.card)
        .border(1., p.t.card_border)
        .shadow(2., 10., p.t.shadow_soft)
        .child(
            icon(action_icon(&id), 18.)
                .key(format!("hub-{id}"))
                .color(p.accent)
                .transition(pop()),
        )
        .child(
            text(name)
                .font(STRONG)
                .color(p.t.text)
                .max_w(96.)
                .truncate(),
        )
        .child(
            row()
                .gap(3.)
                .role("button")
                .label("Close")
                .focusable(true)
                .press_scale(0.94)
                .on_press(|p: &mut Panel| p.cancel())
                .help("Close")
                .child(keycap(p, "esc")),
        );
    disc.child(hub)
}
fn list(panel: &Panel, p: Paint) -> El {
    let mut menu = glass(p, col())
        .key("list")
        .role("menu")
        .label("WheelAI actions")
        .w(248.)
        .padding(6.)
        .gap(2.)
        .radius(14.)
        .transition(pop());
    for (i, (id, name)) in panel.actions.iter().enumerate() {
        let on = panel.at == i;
        menu = menu.child(
            row()
                .key(format!("slot-{i}"))
                .role("menuitem")
                .label(name.clone())
                .focusable(true)
                .h(34.)
                .px(10.)
                .gap(10.)
                .radius(8.)
                .center_y()
                .fill(if on { p.soft } else { Color::TRANSPARENT })
                .on_hover(move |p: &mut Panel| p.at = i)
                .on_press(move |p: &mut Panel| p.choose(i))
                .transition(rise())
                .enter_delay(0.02 * i as f32)
                .child(icon(action_icon(id), 16.).color(if on {
                    p.accent
                } else {
                    p.t.text_secondary
                }))
                .child(label(p, name.clone()).grow(1.).truncate())
                .child(keycap(p, &(i + 1).to_string())),
        )
    }
    menu
}
/// A compact status capsule.
fn pill(p: Paint, key: &str) -> El {
    glass(p, row())
        .key(key)
        .role("status")
        .min_h(48.)
        .pl(10.)
        .pr(8.)
        .py(8.)
        .gap(10.)
        .radius(24.)
        .center_y()
        .transition(pop())
}
fn badge(c: Color, i: &'static rune::Icon) -> El {
    el().size(30., 30.)
        .radius(15.)
        .center()
        .fill(c)
        .child(icon(i, 16.).color(Color::WHITE))
}
fn words(p: Paint, title: &str, detail: &str) -> El {
    col().gap(1.).child(strong(p, title)).child(
        text(detail.to_string())
            .font(CAPTION)
            .color(p.t.text_secondary),
    )
}
fn prompt(panel: &Panel, p: Paint, action: &str) -> El {
    let translate = action == "translate";
    let name = if translate {
        "Target language"
    } else {
        "Custom instruction"
    };
    let field = text_input(&panel.input, type_::BODY)
        .key("instruction")
        .label(name)
        .placeholder(
            if translate {
                "Type a language"
            } else {
                "Describe the change"
            },
            p.t.text_secondary,
        )
        .color(p.t.text)
        .min_h(36.)
        .padding(9.)
        .radius(8.)
        .fill(p.t.control_track)
        .border(1., p.t.card_border)
        .focus_border(p.accent)
        .on_edit(|p: &mut Panel| &mut p.input);
    let mut card = glass(p, col())
        .key("prompt")
        .w(320.)
        .gap(12.)
        .padding(14.)
        .radius(16.)
        .transition(pop())
        .child(
            line()
                .child(badge(p.accent, if translate { &GLOBE } else { &PEN }))
                .child(words(p, name, "Press Return to run, Escape to cancel.")),
        )
        .child(field);
    if translate {
        let query = panel.input.text.trim().to_lowercase();
        let mut chips = row().gap(6.).flex_wrap();
        for language in ai::LANGUAGES
            .iter()
            .copied()
            .filter(|l| l.to_lowercase().contains(&query))
            .take(6)
        {
            chips = chips.child(
                row()
                    .key(language)
                    .role("button")
                    .label(language)
                    .focusable(true)
                    .h(26.)
                    .px(10.)
                    .radius(13.)
                    .center()
                    .fill(p.t.control_track)
                    .hover_fill(p.soft)
                    .press_scale(0.94)
                    .on_press(move |p: &mut Panel| {
                        p.input = TextEdit::new(language);
                        p.submit()
                    })
                    .child(
                        text(language)
                            .font(type_::LABEL)
                            .color(p.t.text)
                            .a11y_hidden(),
                    ),
            )
        }
        card = card.child(chips)
    }
    card.child(
        row()
            .gap(8.)
            .child(el().grow(1.))
            .child(button(p, "Cancel", |p: &mut Panel| p.cancel()))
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
            .gap(2.)
            .padding(4.)
            .radius(22.)
            .center_y()
            .transition(pop())
            .child(
                logo(p, 34.)
                    .radius(17.)
                    .role("button")
                    .label("Open WheelAI")
                    .focusable(true)
                    .hover_scale(1.08)
                    .press_scale(0.92)
                    .help("Open the action wheel")
                    .on_press(|p: &mut Panel| p.app.update(|s, _| s.activate("wheel"))),
            )
            .child(tool(
                p,
                &CLOSE,
                "Hide for this selection",
                |p: &mut Panel| p.app.update(|s, _| s.dismiss_button()),
            )),
        Mode::Busy => pill(p, "busy")
            .child(
                el().size(30., 30.)
                    .radius(15.)
                    .center()
                    .fill(p.soft)
                    .child(spinner(p, 18.)),
            )
            .child(words(p, "Rewriting", "Codex is working on your text"))
            .child(button(p, "Cancel", |p: &mut Panel| p.cancel())),
        Mode::Done => pill(p, "done")
            .child(
                badge(p.good, &CHECK).transition(
                    Transition::scale(0.3)
                        .combined(Transition::opacity())
                        .springs(motion::pair::POP),
                ),
            )
            .child(words(p, "Replaced", "Undo is available for a few seconds"))
            .child(primary(p, "Undo", |p: &mut Panel| {
                p.app.update(|s, _| s.restore())
            })),
        Mode::Message(m) => pill(p, "message")
            .child(badge(p.warn, &ALERT))
            .child(label(p, m).max_w(250.).wrap())
            .child(tool(p, &CLOSE, "Close", |p: &mut Panel| p.cancel())),
        Mode::Recover => pill(p, "recover")
            .child(badge(p.danger, &ALERT))
            .child(words(
                p,
                "Check your draft",
                "Undo could not verify the text",
            ))
            .child(button(p, "Copy original", |p: &mut Panel| {
                p.app.update(|s, tx| {
                    if matches!(s.notification, Some(t) if t > Instant::now()) {
                        tx.copy(ai::SAMPLE)
                    }
                    s.cancel()
                })
            })),
    };
    col().w_full().h_full().center().child(content)
}
