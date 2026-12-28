//! Connecting an AI and putting its connection right: signing in, again or for the first time,
//! giving it another key, testing it, and taking it off the list with nothing left behind.
use super::*;
use crate::providers::{KeyEntry, Link};
use ai::{Door, Fault, Kind, Why};
use rune::{PopupItem, PopupMenu, Tx};
use std::{sync::atomic::Ordering, thread::JoinHandle};

/// A sign-in or a key check under way. Its AI can be taken off the list, or everything reset,
/// before it ends; it's then `void`, and what it saved goes.
#[derive(Default)]
pub struct Ticket {
    pub cancel: AtomicBool,
    void: AtomicBool,
}
/// The sign-ins and key checks under way, and what each AI said when it was last tested.
#[derive(Default)]
pub struct Connecting {
    tickets: Vec<(Kind, Arc<Ticket>)>,
    /// Each AI's latest sign-in, which has to end before another can start: some apps wait for
    /// the browser at a fixed address.
    threads: [Option<JoinHandle<()>>; Kind::ALL.len()],
    tests: [Option<Tested>; Kind::ALL.len()],
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tested {
    Running,
    /// It answered, in this long.
    Works(Duration),
    Failed(Fault),
}

impl State {
    /// Notes a sign-in or key check for `kind`.
    pub fn begin(&mut self, kind: Kind) -> Arc<Ticket> {
        let ticket = Arc::new(Ticket::default());
        self.connecting.tickets.push((kind, ticket.clone()));
        ticket
    }
    /// Notes that `ticket` ended. When it was void yet had already saved a key, that key goes.
    /// Says whether what it found still counts.
    pub fn ended(&mut self, kind: Kind, ticket: &Arc<Ticket>, saved: bool) -> bool {
        self.ended_with(kind, ticket, saved, ai::forget)
    }
    fn ended_with(
        &mut self,
        kind: Kind,
        ticket: &Arc<Ticket>,
        saved: bool,
        forget: impl FnOnce(Kind) -> ai::Check<()>,
    ) -> bool {
        self.connecting
            .tickets
            .retain(|(_, t)| !Arc::ptr_eq(t, ticket));
        let counts = !ticket.void.load(Ordering::Acquire) && self.listed().contains(&kind);
        if saved
            && !counts
            && let Err(e) = forget(kind)
        {
            self.status = e.words.into()
        }
        counts
    }
    /// Ends the sign-ins and key checks for `kind`, or for every AI, keeping nothing of them.
    pub fn void(&mut self, kind: Option<Kind>) {
        for (k, t) in &self.connecting.tickets {
            if kind.is_none_or(|kind| kind == *k) {
                t.void.store(true, Ordering::Release);
                t.cancel.store(true, Ordering::Release)
            }
        }
    }
    /// Signs in, for the first time or again. One still waiting for the browser ends first, so
    /// this is also how its page is opened once more.
    pub fn sign_in(&mut self, kind: Kind) {
        self.stop(kind);
        self.links[kind.index()] = Link::SigningIn;
        self.set_tested(kind, None);
        let before = self.connecting.threads[kind.index()].take();
        let ticket = self.begin(kind);
        let h = self.handle();
        let thread = std::thread::spawn(move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            let browser = h.clone();
            let open = move |url: String| {
                browser.update(move |_, tx| {
                    let _ = tx.open_url(&url);
                })
            };
            let result = ai::sign_in(kind, &open, &ticket.cancel);
            h.update(move |s, tx| {
                tx.animated();
                s.signed_in(kind, &ticket, result)
            });
        });
        self.connecting.threads[kind.index()] = Some(thread);
    }
    fn stop(&mut self, kind: Kind) {
        for (k, t) in &self.connecting.tickets {
            if *k == kind {
                t.cancel.store(true, Ordering::Release)
            }
        }
    }
    fn signed_in(&mut self, kind: Kind, ticket: &Arc<Ticket>, result: ai::Check<()>) {
        let counts = self.ended(kind, ticket, result.is_ok());
        // Another sign-in took this one's place and speaks for the AI now.
        if self.connecting.tickets.iter().any(|(k, _)| *k == kind) {
            return;
        }
        if let (true, Err(e)) = (counts, result)
            && e.why != Why::Cancelled
        {
            self.status = e.words.into()
        }
        self.links[kind.index()] = Link::Checking;
        if counts || kind.door() != Door::App {
            self.refresh(kind)
        }
    }
    /// Stops waiting for the browser. The AI is read again, as an earlier sign-in may still hold.
    pub fn cancel_sign_in(&mut self, kind: Kind) {
        self.stop(kind);
        self.links[kind.index()] = Link::Checking
    }
    /// Closes the key box. A key still being checked isn't kept.
    pub fn close_key(&mut self) {
        if let Some(t) = &self.key.check {
            t.void.store(true, Ordering::Release);
            t.cancel.store(true, Ordering::Release)
        }
        self.key = KeyEntry::default()
    }
    /// Takes an AI off the list, and deletes its key if WheelAI saved one.
    pub fn remove_ai(&mut self, kind: Kind) {
        self.remove_with(kind, ai::forget)
    }
    fn remove_with(&mut self, kind: Kind, forget: impl FnOnce(Kind) -> ai::Check<()>) {
        let before = self.settings.clone();
        let mut p = before.clone();
        p.ais.retain(|a| a.id != kind.id());
        // Still on the list, it keeps its key.
        if let Err(e) = self.commit(p) {
            self.status = e.into();
            return;
        }
        self.void(Some(kind));
        self.set_tested(kind, None);
        if self.key.kind == Some(kind) {
            self.key = KeyEntry::default()
        }
        if kind.door() == Door::App {
            self.status = "Removed. The app itself is still signed in.".into();
            return;
        }
        if let Err(e) = forget(kind) {
            // Back on the list, so the key that stayed isn't out of sight and Remove can be
            // tried again.
            let _ = self.commit(before);
            self.status = format!("{}. Try Remove again.", e.words);
            return;
        }
        self.links[kind.index()] = Link::Checking;
        self.status = if kind == Kind::ChatGpt {
            "Removed, and its sign-in deleted from this computer"
        } else {
            "Removed, and its key deleted from this computer"
        }
        .into()
    }
    pub fn tested(&self, kind: Kind) -> Option<Tested> {
        self.connecting.tests[kind.index()]
    }
    pub fn set_tested(&mut self, kind: Kind, t: Option<Tested>) {
        self.connecting.tests[kind.index()] = t
    }
    /// Asks an AI to correct a short sentence of WheelAI's own, as an action would. Reading its
    /// account alone doesn't show that it answers. It takes one use.
    pub fn test_ai(&mut self, kind: Kind) {
        if self.tested(kind) == Some(Tested::Running) {
            return;
        }
        let Some(model) = self.model(kind) else {
            return self.refresh(kind);
        };
        self.set_tested(kind, Some(Tested::Running));
        let h = self.handle();
        std::thread::spawn(move || {
            let start = Instant::now();
            let result = ai::test(kind, &model, &AtomicBool::new(false));
            let took = start.elapsed();
            h.update(move |s, tx| {
                tx.animated();
                // Taken off the list or signed in again meanwhile, this says nothing.
                if s.tested(kind) != Some(Tested::Running) {
                    return;
                }
                let tested = match result {
                    Ok(()) => Tested::Works(took),
                    Err(e) => Tested::Failed(e),
                };
                s.set_tested(kind, Some(tested));
                if let Err(e) = result
                    && e.why.handover()
                {
                    s.rest(kind, e.why)
                }
            });
        });
    }
    /// What can be done with an AI on the list, from its ⋯ button.
    pub fn ai_menu(&mut self, kind: Kind, tx: &mut Tx) {
        let mut menu = PopupMenu::new();
        if matches!(self.link(kind), Link::Ready(_)) {
            menu = menu.item(PopupItem::new("test", "Test connection"));
        }
        menu = match kind.door() {
            Door::Key => menu.item(PopupItem::new("key", "Change key…")),
            _ => menu.item(PopupItem::new("sign-in", "Sign in again…")),
        };
        if let Some(url) = kind.key_page() {
            menu = menu.item(PopupItem::new(url, "Manage keys on its website"));
        }
        if let Some(url) = kind.usage_page() {
            menu = menu.item(PopupItem::new(url, "See usage on its website"));
        }
        let menu = menu.separator().item(PopupItem::new("remove", "Remove"));
        tx.popup_menu(
            menu,
            format!("more-{}", kind.id()),
            move |s: &mut State, picked, tx| match picked {
                Some("test") => s.test_ai(kind),
                Some("key") => s.ask_key(kind),
                Some("sign-in") => s.sign_in(kind),
                Some("remove") => s.remove_ai(kind),
                Some(url) => {
                    let _ = tx.open_url(url);
                }
                None => {}
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_tests::ready;
    use crate::native_tests::scratch_state;
    use std::cell::Cell;
    const FREE: Kind = Kind::OpenRouter;

    fn with_openrouter() -> (State, tempfile::TempDir) {
        let (mut s, dir) = scratch_state();
        s.change(|p| p.ais = vec![wheelai_core::Ai::new(FREE.id())]);
        (s, dir)
    }
    #[test]
    fn a_sign_in_that_ends_after_its_ai_was_removed_leaves_no_key() {
        let (mut s, _dir) = with_openrouter();
        let ticket = s.begin(FREE);
        s.remove_with(FREE, |_| Ok(()));
        assert!(ticket.cancel.load(Ordering::Acquire));
        // The browser had just come back: the key was saved after the removal deleted it.
        let gone = Cell::new(0);
        let forget = |_| {
            gone.set(gone.get() + 1);
            Ok(())
        };
        assert!(!s.ended_with(FREE, &ticket, true, forget));
        assert_eq!(gone.get(), 1);
        assert!(s.connecting.tickets.is_empty());
        // Added again meanwhile, the old sign-in still doesn't count.
        let ticket = {
            s.change(|p| p.ais = vec![wheelai_core::Ai::new(FREE.id())]);
            let t = s.begin(FREE);
            s.remove_with(FREE, |_| Ok(()));
            s.change(|p| p.ais = vec![wheelai_core::Ai::new(FREE.id())]);
            t
        };
        assert!(!s.ended_with(FREE, &ticket, true, forget));
        assert_eq!(gone.get(), 2);
        // One that saved nothing has nothing to delete, and one that counts keeps its key.
        s.void(None);
        let ticket = s.begin(FREE);
        assert!(s.ended_with(FREE, &ticket, true, |_| panic!("the key went")));
    }
    #[test]
    fn a_reset_ends_sign_ins_and_key_checks() {
        let (mut s, _dir) = with_openrouter();
        let (sign_in, check) = (s.begin(FREE), s.begin(Kind::Groq));
        assert_eq!(s.reset_with(|| Ok(())), Ok(()));
        for t in [&sign_in, &check] {
            assert!(t.cancel.load(Ordering::Acquire) && t.void.load(Ordering::Acquire));
        }
    }
    #[test]
    fn a_key_that_wont_go_keeps_its_ai_on_the_list() {
        let (mut s, _dir) = with_openrouter();
        s.remove_with(FREE, |_| Err("Couldn't remove the key".into()));
        assert_eq!(s.listed(), [FREE]);
        assert_eq!(s.status, "Couldn't remove the key. Try Remove again.");
        s.remove_with(FREE, |_| Ok(()));
        assert!(s.listed().is_empty() && s.status.contains("deleted"));
    }
    #[test]
    fn chatgpt_and_codex_come_and_go_apart() {
        let (chatgpt, codex) = (Kind::ChatGpt, Kind::Codex);
        let (mut s, _dir) = scratch_state();
        s.change(|p| {
            p.ais = [codex, chatgpt]
                .map(|k| wheelai_core::Ai::new(k.id()))
                .into()
        });
        for k in [codex, chatgpt] {
            s.links[k.index()] = ready("gpt-6-luna", None)
        }
        s.remove_with(chatgpt, |_| Ok(()));
        assert!(s.status.contains("sign-in deleted"));
        assert_eq!(s.listed(), [codex]);
        assert_eq!(s.route().unwrap()[0].0, codex);
    }
    #[test]
    fn closing_the_key_box_drops_the_key_being_checked() {
        let (mut s, _dir) = scratch_state();
        s.change(|p| p.ais = vec![wheelai_core::Ai::new(Kind::Groq.id())]);
        s.links[Kind::Groq.index()] = ready("gpt-oss-20b", None);
        s.ask_key(Kind::Groq);
        let ticket = s.begin(Kind::Groq);
        s.key.check = Some(ticket.clone());
        s.close_key();
        assert!(ticket.cancel.load(Ordering::Acquire) && s.key.kind.is_none());
        // The key it already had still works.
        assert!(s.route().is_ok());
    }
    #[test]
    fn taking_an_ai_off_forgets_its_test() {
        let (mut s, _dir) = with_openrouter();
        s.set_tested(FREE, Some(Tested::Works(Duration::from_secs(2))));
        s.remove_with(FREE, |_| Ok(()));
        assert_eq!(s.tested(FREE), None);
    }
}
