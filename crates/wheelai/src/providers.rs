//! The AIs that run actions: linking Codex and Copilot, choosing a model, and the AI page.
use super::*;
use crate::ui::*;
use ai::{Account, Kind, Model};
use rune::{El, PopupItem, PopupMenu, Tx, col, el, icon, row, text};
use std::time::{SystemTime, UNIX_EPOCH};

/// Where a provider stands with this account.
pub enum Link {
    Checking,
    SigningIn,
    Ready(Account),
    Failed(&'static str),
}
fn slot(kind: Kind) -> usize {
    match kind {
        Kind::Codex => 0,
        Kind::Copilot => 1,
    }
}
fn chosen(p: &Preferences, kind: Kind) -> &str {
    match kind {
        Kind::Codex => &p.codex_model,
        Kind::Copilot => &p.copilot_model,
    }
}
fn cost_word(cost: u8) -> &'static str {
    ["Low cost", "Medium cost", "High cost", "Very high cost"][cost.min(3) as usize]
}
fn glyph_for(kind: Kind) -> &'static rune::Icon {
    match kind {
        Kind::Codex => &PROMPT,
        Kind::Copilot => &BOT,
    }
}

impl State {
    pub fn link(&self, kind: Kind) -> &Link {
        &self.links[slot(kind)]
    }
    pub fn refresh_all(&mut self) {
        #[cfg(debug_assertions)]
        if std::env::var("WHEELAI_PREVIEW").as_deref() == Ok("linked") {
            return preview(self);
        }
        for kind in Kind::ALL {
            self.refresh(kind)
        }
    }
    pub fn refresh(&mut self, kind: Kind) {
        self.links[slot(kind)] = Link::Checking;
        let h = self.handle();
        std::thread::spawn(move || {
            let link = match ai::account(kind, &AtomicBool::new(false)) {
                Ok(a) => Link::Ready(a),
                Err(e) => Link::Failed(e),
            };
            h.update(move |s, _| s.links[slot(kind)] = link);
        });
    }
    fn sign_in(&mut self, kind: Kind) {
        self.links[slot(kind)] = Link::SigningIn;
        let h = self.handle();
        std::thread::spawn(move || {
            let result = ai::sign_in(kind, &AtomicBool::new(false));
            h.update(move |s, _| {
                if let Err(e) = result {
                    s.status = e.into()
                }
                s.refresh(kind)
            });
        });
    }
    /// The model this provider would use: the one chosen, or else the cheapest offered.
    pub fn model(&self, kind: Kind) -> Option<Model> {
        let Link::Ready(a) = self.link(kind) else {
            return None;
        };
        let id = chosen(&self.settings, kind);
        a.models
            .iter()
            .find(|m| m.id == id)
            .or_else(|| ai::cheapest(&a.models))
            .cloned()
    }
    /// Who runs an action, in order: the chosen AI, then the backup. One out of usage goes last.
    pub fn route(&self) -> Result<Vec<(Kind, Model)>, &'static str> {
        let primary = Kind::from_id(&self.settings.provider);
        let mut kinds = vec![primary];
        if self.settings.fallback {
            kinds.push(primary.other())
        }
        let spent = |k: &Kind| matches!(self.link(*k), Link::Ready(a) if a.usage.is_some_and(|u| u.used >= 100));
        kinds.sort_by_key(spent);
        let route: Vec<_> = kinds
            .into_iter()
            .filter_map(|k| self.model(k).map(|m| (k, m)))
            .collect();
        if route.is_empty() {
            return Err(match self.link(primary) {
                Link::Failed(e) => e,
                _ => "Still connecting to the AI. Try again in a moment.",
            });
        }
        Ok(route)
    }
    fn pick_model(&mut self, kind: Kind, tx: &mut Tx) {
        let Link::Ready(a) = self.link(kind) else {
            return;
        };
        let current = chosen(&self.settings, kind).to_string();
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("auto", "Cheapest available").checked(current.is_empty()))
            .separator();
        for m in &a.models {
            menu = menu.item(
                PopupItem::new(m.id.clone(), format!("{} · {}", m.name, cost_word(m.cost)))
                    .checked(m.id == current),
            )
        }
        let anchor = format!("model-{}", kind.id());
        tx.popup_menu(menu, anchor, move |s: &mut State, picked, _| {
            let Some(id) = picked else { return };
            let id = if id == "auto" { "" } else { id }.to_string();
            s.change(|p| match kind {
                Kind::Codex => p.codex_model = id,
                Kind::Copilot => p.copilot_model = id,
            })
        });
    }
}

/// Debug builds preview linked accounts headlessly: `WHEELAI_PREVIEW=linked wheelai --snap …`.
#[cfg(debug_assertions)]
pub fn preview(s: &mut State) {
    if std::env::var("WHEELAI_PREVIEW").as_deref() != Ok("linked") {
        return;
    }
    let model = |id: &str, name: &str, cost| Model {
        id: id.into(),
        name: name.into(),
        detail: String::new(),
        cost,
        efforts: vec![],
    };
    s.links = [
        Link::Ready(Account {
            label: "ChatGPT Plus".into(),
            models: vec![
                model("gpt-6.3-astra", "GPT-6.3-Astra", 3),
                model("gpt-6-luna", "GPT-6-Luna", 0),
            ],
            usage: Some(ai::Usage {
                used: 66,
                resets_at: None,
            }),
        }),
        Link::Failed("Sign in to Copilot"),
    ];
}
/// How much of the current usage window is left, as ticks and a percentage.
fn usage(p: Paint, a: &Account) -> El {
    let Some(u) = a.usage else { return el() };
    let left = 100 - u.used.min(100);
    let mut ticks = row().gap(2.);
    for i in 0..8u8 {
        let on = (i as u32 * 100) < (left as u32 * 8);
        ticks = ticks.child(el().size(2., 11.).radius(1.).fill(if on {
            p.t.text_secondary
        } else {
            p.t.control_off
        }))
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let reset = u.resets_at.filter(|r| *r > now).map(|r| {
        let m = (r - now).div_ceil(60);
        if m >= 60 {
            format!("Resets in {} h {} min", m / 60, m % 60)
        } else {
            format!("Resets in {m} min")
        }
    });
    let mut r = line().gap(7.).child(ticks).child(
        text(format!("{left}% left"))
            .font(SMALL)
            .color(p.t.text_secondary),
    );
    if let Some(reset) = reset {
        r = r.help(reset)
    }
    r
}
fn model_button(s: &State, p: Paint, kind: Kind) -> El {
    let Some(m) = s.model(kind) else { return el() };
    row()
        .key(format!("model-{}", kind.id()))
        .role("button")
        .label(format!("{} model: {}", kind.name(), m.name))
        .focusable(true)
        .h(28.)
        .pl(10.)
        .pr(8.)
        .gap(6.)
        .radius(7.)
        .center_y()
        .hover_fill(p.t.control_track)
        .press_scale(0.97)
        .help(m.detail.clone())
        .on_press(move |s: &mut State, tx: &mut Tx| s.pick_model(kind, tx))
        .child(text(m.name).font(MEDIUM).color(p.t.text).a11y_hidden())
        .child(icon(&CHEVRON, 12.).color(p.t.text_secondary))
}
fn provider(s: &State, p: Paint, kind: Kind) -> El {
    let (detail, trailing) = match s.link(kind) {
        Link::Checking => ("Connecting…".to_string(), spinner(p, 14.)),
        Link::SigningIn => (
            "Finish signing in in your browser…".to_string(),
            spinner(p, 14.),
        ),
        Link::Failed(e) if e.starts_with("Sign in") => (
            "Not signed in".to_string(),
            button(p, "Sign in…", move |s: &mut State| s.sign_in(kind)),
        ),
        Link::Failed(e) => (
            e.to_string(),
            tool(p, &REPHRASE, "Check again", move |s: &mut State| {
                s.refresh(kind)
            }),
        ),
        Link::Ready(a) => (
            a.label.clone(),
            line()
                .gap(14.)
                .child(usage(p, a))
                .child(model_button(s, p, kind)),
        ),
    };
    row()
        .key(kind.id())
        .min_h(56.)
        .px(14.)
        .py(10.)
        .gap(12.)
        .center_y()
        .child(icon(glyph_for(kind), 18.).color(p.t.text))
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, kind.name()))
                .child(note(p, detail)),
        )
        .child(trailing)
}
/// The primary AI and its model, for the Home page.
/// Whether the chosen AI can't run actions until something is fixed on the AI page.
pub fn stuck(s: &State) -> bool {
    matches!(s.link(Kind::from_id(&s.settings.provider)), Link::Failed(_))
}
pub fn summary(s: &State, p: Paint) -> El {
    let kind = Kind::from_id(&s.settings.provider);
    let (words, c) = match s.link(kind) {
        Link::Ready(_) => (s.model(kind).map(|m| m.name).unwrap_or_default(), p.good),
        Link::Checking | Link::SigningIn => ("Connecting…".into(), p.t.text_secondary),
        Link::Failed(e) => ((*e).into(), p.warn),
    };
    status(p, words, c)
}
pub fn page(s: &State, p: Paint) -> El {
    let ps = &s.settings;
    let names = ["Codex", "Copilot"];
    let at = usize::from(ps.provider == "copilot");
    col()
        .gap(24.)
        .child(note(
            p,
            "WheelAI uses the AI apps you're already signed in to. Your text goes only to the one running the action.",
        ))
        .child(group(
            p,
            "defaults",
            "Defaults",
            [
                item(
                    p,
                    "Run actions with",
                    "",
                    segmented(p, "provider", &names, at, |s: &mut State, v| {
                        s.change(|p| p.provider = v.to_lowercase())
                    }),
                ),
                item(
                    p,
                    "Use the other as backup",
                    "When the first is out of usage or offline.",
                    switch(p, "Use the other as backup", ps.fallback, |s: &mut State| {
                        s.change(|p| p.fallback = !p.fallback)
                    }),
                ),
            ],
        ))
        .child(
            col()
                .key("providers")
                .gap(8.)
                .child(
                    row()
                        .justify_between()
                        .center_y()
                        .child(heading(p, "Providers"))
                        .child(button(p, "Check again", State::refresh_all).h(24.)),
                )
                .child(group(p, "list", "", Kind::ALL.map(|k| provider(s, p, k)))),
        )
}
