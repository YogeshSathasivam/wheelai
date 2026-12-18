use super::*;
use rune::{
    Cx, El, Key, KeyEvent, Tx, col, row, text, text_input,
    tok::{self, Theme, type_},
};
use views::{label, note};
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
        Self {
            app,
            mode: Mode::Floating,
            input: TextEdit::new(""),
            actions: vec![],
            at: 0,
            list: false,
            appearance: "System".into(),
        }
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
    match e.key {
        Key::Escape => p.cancel(),
        Key::Enter if matches!(p.mode, Mode::Input(_)) => p.submit(),
        Key::Enter if matches!(p.mode, Mode::Wheel) => p.choose(p.at),
        Key::Right | Key::Down if matches!(p.mode, Mode::Wheel) => p.at = (p.at + 1) % 8,
        Key::Left | Key::Up if matches!(p.mode, Mode::Wheel) => p.at = (p.at + 7) % 8,
        _ => return false,
    }
    true
}
fn control(t: Theme, name: &str, f: impl Fn(&mut Panel) + 'static) -> El {
    row()
        .h(32.)
        .px(9.)
        .radius(15.)
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .center()
        .fill(t.card)
        .border(1., t.card_border)
        .on_press(f)
        .child(text(name.to_string()).font(type_::LABEL).color(t.text))
}
fn wheel(p: &Panel, t: Theme) -> El {
    let mut body = if p.list {
        col().w(208.).gap(5.).padding(12.).radius(16.).fill(t.bg)
    } else {
        col()
            .size(388., 388.)
            .radius(194.)
            .fill(t.bg)
            .border(1., t.card_border)
            .center()
    };
    for (i, (_, name)) in p.actions.iter().enumerate() {
        let mut item = control(t, name, move |p| p.choose(i))
            .key(format!("slot-{i}"))
            .hover(tok::accent(0, true).alpha(0.18));
        if p.at == i {
            item = item.border(2., tok::accent(0, true))
        }
        if !p.list {
            let a = std::f32::consts::FRAC_PI_4 * i as f32;
            item = item
                .w(110.)
                .absolute(139. + a.sin() * 132., 178. - a.cos() * 132.)
        }
        body = body.child(item)
    }
    let center = col()
        .center()
        .gap(6.)
        .child(note(t, "Codex"))
        .child(control(t, "Close", |p| p.cancel()));
    body.child(center)
}
pub fn view(p: &Panel, cx: &mut Cx<Panel>) -> El {
    let t = tok::theme(match p.appearance.as_str() {
        "Dark" => true,
        "Light" => false,
        _ => cx.system_dark(),
    });
    let pill = || {
        row()
            .padding(10.)
            .gap(8.)
            .radius(20.)
            .center_y()
            .fill(t.bg)
            .border(1., t.card_border)
    };
    let content = match &p.mode {
        Mode::Wheel => wheel(p, t),
        Mode::Floating => row()
            .gap(3.)
            .child(control(t, "wheelai", |p| {
                p.app.update(|s, _| s.activate("wheel"))
            }))
            .child(control(t, "×", |p| {
                p.app.update(|s, _| s.dismiss_button())
            })),
        Mode::Input(action) => {
            let name = if action == "translate" {
                "Target language"
            } else {
                "Custom instruction"
            };
            let field = text_input(&p.input, type_::BODY)
                .key("instruction")
                .label(name)
                .color(t.text)
                .min_h(50.)
                .on_edit(|p: &mut Panel| &mut p.input);
            let actions = row()
                .gap(8.)
                .child(control(t, "Cancel", |p| p.cancel()))
                .child(control(t, "Run", |p| p.submit()));
            let mut content = col()
                .w(320.)
                .gap(8.)
                .padding(14.)
                .radius(16.)
                .fill(t.bg)
                .child(label(t, name))
                .child(field);
            if action == "translate" {
                let query = p.input.text.trim().to_lowercase();
                for language in ai::LANGUAGES
                    .iter()
                    .filter(|l| l.to_lowercase().contains(&query))
                    .take(5)
                {
                    content = content.child(
                        control(t, language, move |p| {
                            p.input = TextEdit::new(*language);
                            p.submit()
                        })
                        .key(*language),
                    )
                }
            }
            content.child(actions)
        }
        Mode::Busy => pill()
            .child(label(t, "Codex · Rewriting sample…"))
            .child(control(t, "Cancel", |p| p.cancel())),
        Mode::Done => pill()
            .child(label(t, "Sample updated"))
            .child(control(t, "Undo", |p| p.app.update(|s, _| s.restore()))),
        Mode::Message(m) => pill()
            .child(label(t, m).w(272.))
            .child(control(t, "Close", |p| p.cancel())),
        Mode::Recover => {
            pill()
                .child(label(t, "Check your draft"))
                .child(control(t, "Copy original", |p| {
                    p.app.update(|s, tx| {
                        if matches!(s.notification,Some(t) if t>Instant::now()) {
                            tx.copy(ai::SAMPLE)
                        }
                        s.cancel()
                    })
                }))
        }
    };
    col()
        .w_full()
        .h_full()
        .center()
        .child(content.key(format!("{:?}", std::mem::discriminant(&p.mode))))
}
