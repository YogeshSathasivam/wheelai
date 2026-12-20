//! The AIs that run actions: linking them, choosing a model for each and the order they run in.
use super::*;
use crate::ui::*;
use ai::{Account, Billing, Door, Kind, Model};
use rune::{El, PopupItem, PopupMenu, SecretInput, TextEdit, Tx};
use wheelai_core::Ai;

/// Where an AI stands with this account.
pub enum Link {
    Checking,
    SigningIn,
    Ready(Account),
    Failed(&'static str),
}
/// A key being pasted on the AI page. The field is masked, never copied and wiped when dropped.
/// An AI without a fixed address also takes its address and, for some, a model.
#[derive(Default)]
pub struct KeyEntry {
    pub kind: Option<Kind>,
    pub input: SecretInput,
    pub address: TextEdit,
    pub model: TextEdit,
    pub busy: bool,
    pub error: Option<&'static str>,
}
/// An AI being dragged by its handle: where it was, where it would land and how far it moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reorder {
    pub kind: Kind,
    pub from: usize,
    pub to: usize,
    pub dy: f32,
}
/// About one AI row with its hairline, the distance a drag travels to pass one place.
pub const ROW: f32 = 57.;
impl Reorder {
    /// The list as it would be if the AI landed now.
    pub fn apply(&self, listed: &mut Vec<Kind>) {
        if let Some(i) = listed.iter().position(|k| *k == self.kind) {
            let k = listed.remove(i);
            listed.insert(self.to.min(listed.len()), k)
        }
    }
}

impl State {
    pub fn link(&self, kind: Kind) -> &Link {
        &self.links[kind.index()]
    }
    pub fn refresh_all(&mut self) {
        #[cfg(debug_assertions)]
        if std::env::var("WHEELAI_PREVIEW").as_deref() == Ok("linked") {
            return preview(self);
        }
        self.resting = Default::default();
        for kind in Kind::ALL {
            self.refresh(kind)
        }
    }
    /// Reads where this AI stands. One that's ready stays usable while it's read again.
    pub fn refresh(&mut self, kind: Kind) {
        if !matches!(self.link(kind), Link::Ready(_)) {
            self.links[kind.index()] = Link::Checking;
        }
        let h = self.handle();
        std::thread::spawn(move || {
            let link = match ai::account(kind, &AtomicBool::new(false)) {
                Ok(a) => Link::Ready(a),
                Err(e) => Link::Failed(e),
            };
            h.update(move |s, tx| {
                tx.animated();
                s.links[kind.index()] = link
            });
        });
    }
    pub fn sign_in(&mut self, kind: Kind) {
        self.links[kind.index()] = Link::SigningIn;
        let h = self.handle();
        std::thread::spawn(move || {
            let browser = h.clone();
            let open = move |url: String| {
                browser.update(move |_, tx| {
                    let _ = tx.open_url(&url);
                })
            };
            let result = ai::sign_in(kind, &open, &AtomicBool::new(false));
            h.update(move |s, tx| {
                tx.animated();
                if let Err(e) = result {
                    s.status = e.into()
                }
                s.refresh(kind)
            });
        });
    }
    /// The AIs in the user's order. One this build doesn't know is skipped.
    pub fn listed(&self) -> Vec<Kind> {
        self.settings
            .ais
            .iter()
            .filter_map(|a| Kind::from_id(&a.id))
            .collect()
    }
    /// The AI that runs actions while it can.
    pub fn first(&self) -> Option<Kind> {
        self.listed().first().copied()
    }
    /// The model this AI would use: the one chosen, or else the cheapest offered.
    pub fn model(&self, kind: Kind) -> Option<Model> {
        let Link::Ready(a) = self.link(kind) else {
            return None;
        };
        let id = self.settings.model(kind.id());
        a.models
            .iter()
            .find(|m| m.id == id)
            .or_else(|| ai::cheapest(&a.models))
            .cloned()
    }
    /// What an action costs with this AI's model.
    pub fn billing(&self, kind: Kind) -> Billing {
        kind.billing(&self.model(kind).map(|m| m.id).unwrap_or_default())
    }
    /// Whether this AI is out of usage, or resting after a limit or a busy reply.
    pub fn tired(&self, kind: Kind) -> bool {
        self.resting[kind.index()].is_some_and(|t| t > Instant::now())
            || matches!(self.link(kind), Link::Ready(a) if a.usage.is_some_and(|u| u.spent()))
    }
    /// Who runs an action, in order: the list's order, free ones first when asked. Tired AIs
    /// are skipped while another can run it, and tried last when none can.
    pub fn route(&self) -> Result<Vec<(Kind, Model)>, &'static str> {
        let mut kinds = self.listed();
        let Some(&first) = kinds.first() else {
            return Err("Add an AI on the AI page");
        };
        if self.settings.free_first {
            kinds.sort_by_key(|k| self.billing(*k).rank());
        }
        kinds.sort_by_key(|k| self.tired(*k));
        let mut route: Vec<_> = kinds
            .into_iter()
            .filter_map(|k| self.model(k).map(|m| (k, m)))
            .collect();
        if route.iter().any(|(k, _)| !self.tired(*k)) {
            route.retain(|(k, _)| !self.tired(*k))
        }
        if route.is_empty() {
            return Err(match self.link(first) {
                Link::Failed(e) => e,
                _ => "Still connecting to the AI. Try again in a moment.",
            });
        }
        Ok(route)
    }
    /// The AI that runs actions while all is well: the first on the list, or the first free one
    /// when free options go first.
    pub fn preferred(&self) -> Option<Kind> {
        let mut kinds = self.listed();
        if self.settings.free_first {
            kinds.sort_by_key(|k| self.billing(*k).rank());
        }
        kinds.first().copied()
    }
    /// After an AI didn't take an action: a limit or empty credit rests it ten minutes, and a
    /// busy or unreachable one a minute, so the others go first. Unless it was only busy, its
    /// row is read again quietly, to show its usage or what to fix.
    pub fn rest(&mut self, kind: Kind, e: &str) {
        let passing = e.contains("is busy") || e.contains("unreachable");
        let rest = if e.contains("limit reached") || e.contains("out of credit") {
            600
        } else if passing {
            60
        } else {
            0
        };
        if rest > 0 {
            self.resting[kind.index()] = Some(Instant::now() + Duration::from_secs(rest))
        }
        if !passing {
            self.refresh(kind)
        }
    }
    pub fn pick_model(&mut self, kind: Kind, tx: &mut Tx) {
        let Link::Ready(a) = self.link(kind) else {
            return;
        };
        let current = self.settings.model(kind.id()).to_string();
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("*cheapest", "Cheapest available").checked(current.is_empty()))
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
            let id = if id == "*cheapest" { "" } else { id }.to_string();
            s.change(|p| {
                if let Some(a) = p.ais.iter_mut().find(|a| a.id == kind.id()) {
                    a.model = id
                }
            })
        });
    }
    /// Puts an AI at the end of the list, as a backup to those above it, and starts its sign-in
    /// or asks for its key when it needs one.
    pub fn add_ai(&mut self, kind: Kind) {
        if self.listed().contains(&kind) {
            return;
        }
        self.change(|p| p.ais.push(Ai::new(kind.id())));
        if matches!(self.link(kind), Link::Ready(_)) {
            return;
        }
        match kind.door() {
            Door::App => self.refresh(kind),
            Door::Account => self.sign_in(kind),
            Door::Key => {
                self.refresh(kind);
                self.ask_key(kind)
            }
        }
    }
    /// Takes an AI off the list, and deletes its key if WheelAI saved one. The last one stays,
    /// so actions always have somewhere to go.
    pub fn remove_ai(&mut self, kind: Kind) {
        if self.settings.ais.len() <= 1 {
            return;
        }
        self.change(|p| p.ais.retain(|a| a.id != kind.id()));
        if kind.door() != Door::App {
            if let Err(e) = ai::forget(kind) {
                self.status = e.into()
            }
            self.links[kind.index()] = Link::Checking;
            if self.key.kind == Some(kind) {
                self.key = KeyEntry::default()
            }
        }
    }
    /// Opens the key field under this AI.
    pub fn ask_key(&mut self, kind: Kind) {
        self.key = KeyEntry {
            kind: Some(kind),
            ..KeyEntry::default()
        }
    }
    /// Checks the pasted key with its provider and saves it when it works.
    pub fn save_ai_key(&mut self) {
        let Some(kind) = self.key.kind.filter(|_| !self.key.busy) else {
            return;
        };
        if self.key.input.is_empty() {
            self.key.error = Some("Paste your key first");
            return;
        }
        if kind.ask().is_some() && self.key.address.text.trim().is_empty() {
            self.key.error = Some(match kind {
                Kind::Cloudflare => "Enter your account ID first",
                _ => "Enter the address first",
            });
            return;
        }
        let key = self.key.input.take_secret();
        let address = self.key.address.text.clone();
        let model = self.key.model.text.clone();
        self.key.busy = true;
        self.key.error = None;
        let h = self.handle();
        std::thread::spawn(move || {
            let result = key
                .expose_secret(|k| ai::add_key(kind, k, &address, &model, &AtomicBool::new(false)));
            drop(key);
            h.update(move |s, tx| {
                tx.animated();
                s.key.busy = false;
                match result {
                    Ok(a) => {
                        s.key = KeyEntry::default();
                        s.links[kind.index()] = Link::Ready(a)
                    }
                    Err(e) => s.key.error = Some(e),
                }
            });
        });
    }
    /// Moves an AI one place up or down the list.
    pub fn move_ai(&mut self, kind: Kind, up: bool) {
        self.change(|p| {
            let Some(i) = p.ais.iter().position(|a| a.id == kind.id()) else {
                return;
            };
            let j = if up { i.checked_sub(1) } else { Some(i + 1) };
            if let Some(j) = j.filter(|j| *j < p.ais.len()) {
                p.ais.swap(i, j)
            }
        })
    }
    /// Moves an AI to place `to` on the list.
    pub fn move_ai_to(&mut self, kind: Kind, to: usize) {
        let listed = self.listed();
        let Some(target) = listed.get(to.min(listed.len().saturating_sub(1))) else {
            return;
        };
        if *target == kind {
            return;
        }
        self.change(|p| {
            let (Some(i), Some(j)) = (
                p.ais.iter().position(|a| a.id == kind.id()),
                p.ais.iter().position(|a| a.id == target.id()),
            ) else {
                return;
            };
            let a = p.ais.remove(i);
            p.ais.insert(j, a)
        })
    }
    /// Follows a drag on an AI's handle: the list makes way as it passes, and it lands on
    /// release. A cancelled drag (Esc, or the window losing the pointer) leaves the order alone.
    /// Says whether the list changed shape, so the rows slide rather than jump.
    pub fn drag_ai(&mut self, kind: Kind, d: &rune::Drag) -> bool {
        let of = self.listed().len();
        match d.phase {
            rune::Phase::Down => {
                self.reorder = self
                    .listed()
                    .iter()
                    .position(|k| *k == kind)
                    .map(|from| Reorder {
                        kind,
                        from,
                        to: from,
                        dy: 0.,
                    });
                false
            }
            rune::Phase::Move => {
                let Some(r) = self.reorder.as_mut().filter(|r| r.kind == kind) else {
                    return false;
                };
                let to =
                    (r.from as f32 + (d.dy / ROW).round()).clamp(0., of.saturating_sub(1) as f32);
                let moved = to as usize != r.to;
                r.to = to as usize;
                r.dy = d.dy;
                moved
            }
            rune::Phase::Up => {
                let r = self.reorder.take().filter(|r| r.kind == kind);
                if let Some(r) = r.filter(|r| !d.cancelled() && r.to != r.from) {
                    self.move_ai_to(kind, r.to)
                }
                true
            }
        }
    }
}
pub fn cost_word(cost: u8) -> &'static str {
    ["Low cost", "Medium cost", "High cost", "Very high cost"][cost.min(3) as usize]
}
/// What to say when no AI took the action. A refused answer is final; otherwise a passing
/// problem, since trying again soon may work, or else the first AI's.
pub fn last_word(errors: &[(Kind, &'static str)]) -> &'static str {
    let Some(&(_, last)) = errors.last() else {
        return "Choose a model";
    };
    if !ai::handover(last) {
        return last;
    }
    errors
        .iter()
        .map(|(_, e)| *e)
        .find(|e| e.contains("is busy") || e.contains("unreachable"))
        .unwrap_or(errors[0].1)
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
    for kind in Kind::ALL {
        // A scene may have set an AI already; the startup refresh keeps it.
        if !matches!(s.link(kind), Link::Checking) {
            continue;
        }
        s.links[kind.index()] = match kind {
            Kind::Codex => Link::Ready(Account {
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
            Kind::Copilot => Link::Failed("Sign in to Copilot"),
            Kind::Antigravity => Link::Failed("Install the Antigravity CLI"),
            Kind::OpenRouter => Link::Ready(Account {
                label: "42 free uses left today".into(),
                models: vec![model("openai/gpt-oss-120b:free", "gpt-oss-120b (free)", 0)],
                usage: Some(ai::Usage {
                    used: 16,
                    resets_at: None,
                }),
            }),
            _ => Link::Failed("Add your key"),
        }
    }
}
/// Whether the first AI can't run actions until something is fixed on the AI page.
pub fn stuck(s: &State) -> bool {
    s.first()
        .is_none_or(|k| matches!(s.link(k), Link::Failed(_)))
}
/// The first AI's model, for the Home page.
pub fn summary(s: &State, p: Paint) -> El {
    let Some(kind) = s.first() else {
        return status(p, "Add an AI", p.warn);
    };
    let (words, c) = match s.link(kind) {
        Link::Ready(_) => (s.model(kind).map(|m| m.name).unwrap_or_default(), p.good),
        Link::Checking | Link::SigningIn => ("Connecting…".into(), p.t.text_secondary),
        Link::Failed(e) => ((*e).into(), p.warn),
    };
    status(p, words, c)
}
