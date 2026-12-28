//! The AIs that run actions: linking them, choosing a model for each and the order they run in.
use super::*;
use crate::reorder::{self, List};
use crate::ui::*;
use ai::{Account, Billing, Door, Fault, Kind, Model, Why};
use rune::{El, PopupItem, PopupMenu, SecretInput, TextEdit, Tx};
use wheelai_core::Ai;

/// Where an AI stands with this account.
pub enum Link {
    Checking,
    SigningIn,
    Ready(Account),
    Failed(Fault),
}
/// A key being pasted on the AI page. The field is masked, never copied and wiped when dropped.
/// An AI without a fixed address also takes its address and, for some, a model.
#[derive(Default)]
pub struct KeyEntry {
    pub kind: Option<Kind>,
    pub input: SecretInput,
    pub address: TextEdit,
    pub model: TextEdit,
    /// The check under way, if any: a box opened since is told apart from the one it began in.
    pub check: Option<Arc<()>>,
    pub error: Option<&'static str>,
}
/// About one AI row with its hairline, for a row whose height hasn't been measured yet.
pub const ROW: f32 = 57.;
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
        let kinds: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| self.looked_at(*k))
            .collect();
        for kind in kinds {
            self.refresh(kind)
        }
    }
    /// Whether WheelAI looks at this AI. One reached through an app waits until it's on the list,
    /// apart from the search for someone new (`find_ais`):
    /// looking starts the app, which takes a hundred megabytes or more, and asking `ant` can renew
    /// a sign-in that other tools share.
    pub fn looked_at(&self, kind: Kind) -> bool {
        kind.offered() && (kind.door() != Door::App || self.listed().contains(&kind))
    }
    /// Reads where this AI stands. One that's ready stays usable while it's read again.
    pub fn refresh(&mut self, kind: Kind) {
        if !matches!(self.link(kind), Link::Ready(_)) {
            self.links[kind.index()] = Link::Checking;
        }
        if kind == Kind::OpenRouter {
            self.free_read = ai::now()
        }
        let h = self.handle();
        std::thread::spawn(move || {
            let link = match ai::account(kind, &AtomicBool::new(false)) {
                Ok(a) => Link::Ready(a),
                Err(e) => Link::Failed(e),
            };
            h.update(move |s, tx| {
                tx.animated();
                s.links[kind.index()] = link;
                s.looked(kind)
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
                    s.status = e.words.into()
                }
                s.refresh(kind)
            });
        });
    }
    /// The AIs in the user's order. One this build doesn't know, or can't use here, is skipped.
    pub fn listed(&self) -> Vec<Kind> {
        self.settings
            .ais
            .iter()
            .filter_map(|a| Kind::from_id(&a.id))
            .filter(|k| k.offered())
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
    /// Whether WheelAI picks this AI's model: none was chosen, or the one that was isn't offered
    /// any more, as when OpenRouter stops giving it away.
    pub fn picks(&self, kind: Kind) -> bool {
        let id = self.settings.model(kind.id());
        match self.link(kind) {
            Link::Ready(a) => !a.models.iter().any(|m| m.id == id),
            _ => id.is_empty(),
        }
    }
    /// Whether the free models were read over a day ago, by the clock on the wall: the computer
    /// may have slept.
    pub fn free_due(&self, now: u64) -> bool {
        let kind = Kind::OpenRouter;
        self.listed().contains(&kind)
            && matches!(self.link(kind), Link::Ready(_))
            && now.abs_diff(self.free_read) >= ai::DAY
    }
    /// The model as an action asks for it: with faster answers only when they're switched on.
    fn asked(&self, kind: Kind) -> Option<Model> {
        let mut model = self.model(kind)?;
        model.fast &= kind == Kind::Codex && self.settings.fast_codex;
        Some(model)
    }
    /// Whether Codex is on the list with a model that offers faster answers.
    pub fn can_hurry(&self) -> bool {
        self.listed().contains(&Kind::Codex) && self.model(Kind::Codex).is_some_and(|m| m.fast)
    }
    /// What an action costs with this AI's model.
    pub fn billing(&self, kind: Kind) -> Billing {
        kind.billing()
    }
    /// Whether this AI is out of usage, or resting after a limit or a busy reply.
    pub fn tired(&self, kind: Kind) -> bool {
        self.resting[kind.index()].is_some_and(|t| t > Instant::now())
            || matches!(self.link(kind), Link::Ready(a) if a.usage.is_some_and(|u| u.spent()))
    }
    /// `kinds` in the order they're tried while all is well: as given, or with the free ones
    /// first when free options go first.
    pub fn in_turn(&self, mut kinds: Vec<Kind>) -> Vec<Kind> {
        if self.settings.free_first {
            kinds.sort_by_key(|k| self.billing(*k).rank());
        }
        kinds
    }
    /// Who runs an action, in order: the list's order, free ones first when asked. Tired AIs
    /// are skipped while another can run it, and tried last when none can.
    pub fn route(&self) -> ai::Check<Vec<(Kind, Model)>> {
        let kinds = self.listed();
        let Some(&first) = kinds.first() else {
            return Err(Why::NoModel.say("Add an AI on the AI page"));
        };
        let mut kinds = self.in_turn(kinds);
        kinds.sort_by_key(|k| self.tired(*k));
        let mut route: Vec<_> = kinds
            .into_iter()
            .filter_map(|k| self.asked(k).map(|m| (k, m)))
            .collect();
        if route.iter().any(|(k, _)| !self.tired(*k)) {
            route.retain(|(k, _)| !self.tired(*k))
        }
        if route.is_empty() {
            return Err(match self.link(first) {
                Link::Failed(e) => *e,
                _ => Why::Broken.say("Still connecting to the AI. Try again in a moment."),
            });
        }
        Ok(route)
    }
    /// The AI that runs actions while all is well: the first on the list, or the first free one
    /// when free options go first.
    pub fn preferred(&self) -> Option<Kind> {
        self.in_turn(self.listed()).first().copied()
    }
    /// After an AI didn't take an action: a limit or empty credit rests it ten minutes, and a
    /// busy or unreachable one a minute, so the others go first. Unless it was only busy, its
    /// row is read again quietly, to show its usage or what to fix.
    pub fn rest(&mut self, kind: Kind, why: Why) {
        let rest = match why {
            Why::Limit | Why::NoCredit => 600,
            _ if why.brief() => 60,
            _ => 0,
        };
        if rest > 0 {
            self.resting[kind.index()] = Some(Instant::now() + Duration::from_secs(rest))
        }
        if !why.brief() {
            self.refresh(kind)
        }
    }
    pub fn pick_model(&mut self, kind: Kind, tx: &mut Tx) {
        let Link::Ready(a) = self.link(kind) else {
            return;
        };
        let auto = self.picks(kind);
        let current = self.settings.model(kind.id()).to_string();
        // OpenRouter's are all free, so what each costs goes without saying.
        let free = kind == Kind::OpenRouter;
        let first = if free {
            "Auto: always a free model"
        } else {
            "Cheapest available"
        };
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("*cheapest", first).checked(auto))
            .separator();
        for m in &a.models {
            let name = if free {
                m.name.clone()
            } else {
                format!("{} · {}", m.name, cost_word(m.cost))
            };
            menu = menu.item(PopupItem::new(m.id.clone(), name).checked(!auto && m.id == current))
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
            Door::App if self.signed_out(kind) => self.sign_in(kind),
            Door::App => self.refresh(kind),
            Door::Account => self.sign_in(kind),
            Door::Key => {
                self.refresh(kind);
                self.ask_key(kind)
            }
        }
    }
    /// Takes an AI off the list, and deletes its key if WheelAI saved one.
    pub fn remove_ai(&mut self, kind: Kind) {
        let mut p = self.settings.clone();
        p.ais.retain(|a| a.id != kind.id());
        // Still on the list, it keeps its key.
        if let Err(e) = self.commit(p) {
            self.status = e.into();
            return;
        }
        self.status = "Saved".into();
        if kind.door() != Door::App {
            if let Err(e) = ai::forget(kind) {
                self.status = e.words.into()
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
        let Some(kind) = self.key.kind.filter(|_| self.key.check.is_none()) else {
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
        let mine = Arc::new(());
        self.key.check = Some(mine.clone());
        self.key.error = None;
        let h = self.handle();
        std::thread::spawn(move || {
            let result = key
                .expose_secret(|k| ai::add_key(kind, k, &address, &model, &AtomicBool::new(false)));
            drop(key);
            h.update(move |s, tx| {
                tx.animated();
                s.key_checked(kind, &mine, result)
            });
        });
    }
    /// The provider has answered about `kind`'s key. The box is only touched if it's still the
    /// one this check began in: another AI's may be open by now.
    pub(crate) fn key_checked(&mut self, kind: Kind, mine: &Arc<()>, result: ai::Check<Account>) {
        let open = self
            .key
            .check
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, mine));
        match result {
            // Taken off the list meanwhile, it keeps no key.
            Ok(_) if !self.listed().contains(&kind) => {
                if let Err(e) = ai::forget(kind) {
                    self.status = e.words.into()
                }
            }
            Ok(a) => {
                self.links[kind.index()] = Link::Ready(a);
                if open {
                    self.key = KeyEntry::default()
                }
            }
            Err(e) if open => {
                self.key.check = None;
                self.key.error = Some(e.words)
            }
            Err(_) => {}
        }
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
    /// How tall this AI's row is with its hairline: more than the others when it shows how to
    /// install the app or a key box.
    fn row_height(&self, kind: Kind) -> f32 {
        match self.row_heights[kind.index()] {
            h if h > 0. => h + 1.,
            _ => ROW,
        }
    }
    /// Follows a drag on the handle of the AI at place `at`: the list makes way as it passes,
    /// and it lands on release. Says whether the list changed shape, so the rows slide.
    pub fn drag_ai(&mut self, at: usize, d: &rune::Drag) -> bool {
        let listed = self.listed();
        let rows: Vec<f32> = listed.iter().map(|k| self.row_height(*k)).collect();
        let step = reorder::follow(&mut self.reorder, List::Ais, at, &rows, d);
        if let Some((from, to)) = step.landed {
            self.move_ai_to(listed[from], to)
        }
        step.reshaped
    }
}
pub fn cost_word(cost: u8) -> &'static str {
    ["Low cost", "Medium cost", "High cost", "Very high cost"][cost.min(3) as usize]
}
/// What to say when no AI took the action. A refused answer is final; otherwise a passing
/// problem, since trying again soon may work, or else the first AI's.
pub fn last_word(errors: &[(Kind, Fault)]) -> Fault {
    let Some(&(_, last)) = errors.last() else {
        return Why::NoModel.say("Choose a model");
    };
    if !last.why.handover() {
        return last;
    }
    errors
        .iter()
        .map(|(_, e)| *e)
        .find(|e| e.why.brief())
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
        fast: false,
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
                    Model {
                        fast: true,
                        ..model("gpt-6-luna", "GPT-6-Luna", 0)
                    },
                ],
                usage: Some(ai::Usage {
                    used: 66,
                    resets_at: None,
                }),
            }),
            Kind::Copilot => Link::Failed(Why::SignedOut.say("Sign in to Copilot")),
            Kind::Antigravity => Link::Failed(Why::Missing.say("Install the Antigravity CLI")),
            Kind::OpenRouter => Link::Ready(Account {
                label: "42 free uses left today".into(),
                models: vec![model("openai/gpt-oss-120b:free", "gpt-oss-120b (free)", 0)],
                usage: Some(ai::Usage {
                    used: 16,
                    resets_at: None,
                }),
            }),
            _ => Link::Failed(Why::NoKey.say("Add your key")),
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
        Link::Failed(e) => (e.words.into(), p.warn),
    };
    status(p, words, c)
}
