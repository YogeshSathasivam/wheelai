//! Adding an AI: looking for the ones this computer already has, and the list to choose from,
//! free ones first.
use super::*;
use crate::logos::logo;
use crate::providers::Link;
use crate::ui::*;
use ai::{Billing, Door, Kind, Offer};
use rune::{El, col, row};
use wheelai_core::Ai;

impl State {
    /// Reads where the AIs stand at launch: the person's own, or, once for someone new, every AI
    /// this computer may already have.
    pub fn read_ais(&mut self) {
        if self.settings.find_ais && self.location.is_some() {
            self.find_ais()
        } else {
            self.refresh_all()
        }
    }
    /// Looks for every AI: the apps installed here and the keys WheelAI saved. Nothing else on
    /// the computer is read.
    pub fn find_ais(&mut self) {
        if !self.finding.is_empty() {
            return;
        }
        self.finding = Kind::ALL.into_iter().filter(|k| k.offered()).collect();
        for kind in self.finding.clone() {
            self.refresh(kind)
        }
    }
    /// Looks again when asked. With nothing on the list, what's found goes on it, as it does for
    /// someone new; otherwise it's only offered, so an AI taken off stays off.
    fn check_computer(&mut self) {
        if !self.finding.is_empty() {
            return;
        }
        if self.settings.ais.is_empty() {
            let mut p = self.settings.clone();
            p.find_ais = true;
            if let Err(e) = self.commit(p) {
                self.status = e.into();
                return;
            }
        }
        self.find_ais()
    }
    /// One of the AIs being looked for has answered. For someone new, one that's ready goes on
    /// the list, free ones first; one charged per use waits to be chosen, so no bill is a
    /// surprise. The last to answer ends the search for good.
    pub fn looked(&mut self, kind: Kind) {
        let Some(at) = self.finding.iter().position(|k| *k == kind) else {
            return;
        };
        self.finding.remove(at);
        if !self.settings.find_ais {
            return;
        }
        let mut p = self.settings.clone();
        if matches!(self.link(kind), Link::Ready(_))
            && !self.listed().contains(&kind)
            && self.billing(kind) != Billing::PerUse
        {
            let later =
                |a: &Ai| Kind::from_id(&a.id).is_none_or(|other| other.index() > kind.index());
            let to = p.ais.iter().position(later).unwrap_or(p.ais.len());
            p.ais.insert(to, Ai::new(kind.id()))
        }
        p.find_ais = !self.finding.is_empty();
        if let Err(e) = self.commit(p) {
            self.status = e.into()
        }
    }
    /// Whether this AI's app is here and only needs a sign-in.
    pub fn signed_out(&self, kind: Kind) -> bool {
        kind.door() == Door::App
            && matches!(self.link(kind), Link::Failed(e) if e.why == ai::Why::SignedOut)
    }
    /// The AIs on this computer that aren't on the list.
    pub fn found(&self) -> Vec<Kind> {
        let listed = self.listed();
        Kind::ALL
            .into_iter()
            .filter(|k| k.offered() && !listed.contains(k))
            .filter(|k| matches!(self.link(*k), Link::Ready(_)) || self.signed_out(*k))
            .collect()
    }
}
/// Whether an AI fits what's typed: each word is in its name, its company, its group or its note. "Free"
/// goes by the group alone, as other notes say what isn't free.
fn fits(kind: Kind, typed: &str) -> bool {
    let about = [
        kind.name(),
        kind.company(),
        kind.offer().title(),
        kind.note(),
    ]
    .join(" ")
    .to_lowercase();
    typed.to_lowercase().split_whitespace().all(|w| match w {
        "free" => kind.offer() == Offer::Free,
        _ => about.contains(w),
    })
}
/// An AI not on the list yet: what it costs, who sees the text, and how it's added.
fn addable(s: &State, p: Paint, kind: Kind) -> El {
    let add = match kind.door() {
        _ if matches!(s.link(kind), Link::Ready(_)) => "Add",
        Door::App if s.signed_out(kind) => "Sign in…",
        Door::App => "Add",
        Door::Account => "Sign in…",
        Door::Key => "Add key…",
    };
    // With no AI yet, the free one that needs nothing installed and no key leads.
    let lead = kind == Kind::OpenRouter && s.listed().is_empty();
    let name = if lead {
        format!("{} · Easiest free start", kind.name())
    } else {
        kind.name().to_string()
    };
    let start = move |s: &mut State| s.add_ai(kind);
    row()
        .key(format!("add-{}", kind.id()))
        .min_h(48.)
        .px(14.)
        .py(8.)
        .gap(12.)
        .center_y()
        .child(logo(p, kind, 20.))
        .child(
            col()
                .gap(2.)
                .grow(1.)
                .shrink()
                .child(label(p, name))
                .child(note(p, kind.note()))
                .help(format!("Your text goes to {}.", kind.company())),
        )
        .child(if lead {
            primary(p, add, start)
        } else {
            button(p, add, start)
        })
}
/// Looks for AIs on this computer. It stays the same button while it looks: were it replaced, the
/// focus it was clicked into would move on to the search box.
fn check(s: &State, p: Paint) -> El {
    let looking = !s.finding.is_empty();
    let name = if looking {
        "Checking this computer…"
    } else {
        "Check this computer"
    };
    button(p, name, State::check_computer)
        .key("check-computer")
        .h(24.)
        .children(looking.then(|| spinner(p, 14.)))
}
/// Every AI that can still be added: the ones found here, then the rest by what they cost.
pub fn section(s: &State, p: Paint) -> Option<El> {
    let listed = s.listed();
    let typed = &s.ai_search.text;
    let left: Vec<Kind> = Kind::ALL
        .into_iter()
        .filter(|k| k.offered() && !listed.contains(k))
        .collect();
    if left.is_empty() {
        return None;
    }
    let (here, others): (Vec<Kind>, Vec<Kind>) = {
        let found = s.found();
        left.into_iter()
            .filter(|k| fits(*k, typed))
            .partition(|k| found.contains(k))
    };
    let mut c = col()
        .key("add")
        .gap(12.)
        .child(
            row()
                .justify_between()
                .center_y()
                .child(heading(p, "Add an AI"))
                .child(check(s, p)),
        )
        .child(search(p, "ai-search", &s.ai_search, "Search AIs", |s| {
            &mut s.ai_search
        }));
    if here.is_empty() && others.is_empty() {
        return Some(c.child(note(p, "No AI matches. Try a name, a company or “free”.").ml(2.)));
    }
    let rows = |kinds: Vec<Kind>| kinds.into_iter().map(|k| addable(s, p, k));
    if !here.is_empty() {
        c = c.child(group(p, "found", "On this computer", rows(here)))
    }
    for offer in Offer::ALL {
        let kinds: Vec<Kind> = others
            .iter()
            .copied()
            .filter(|k| k.offer() == offer)
            .collect();
        if !kinds.is_empty() {
            c = c.child(group(p, offer.title(), offer.title(), rows(kinds)))
        }
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_tests::ready;
    use crate::native_tests::scratch_state;
    use crate::providers::Link::Failed;
    use Kind::{Anthropic, AnthropicSignIn, Codex, Compatible, Copilot, Groq, OpenRouter};

    /// Someone new, with each AI answering in turn.
    fn first_run(answers: &[(Kind, Link)]) -> (State, tempfile::TempDir) {
        let (mut s, dir) = scratch_state();
        assert!(s.settings.find_ais && s.listed().is_empty());
        s.finding = answers.iter().map(|(k, _)| *k).collect();
        for (kind, link) in answers {
            s.links[kind.index()] = match link {
                Link::Ready(a) => Link::Ready(a.clone()),
                Failed(e) => Failed(*e),
                _ => Link::Checking,
            };
            s.looked(*kind)
        }
        (s, dir)
    }
    #[test]
    fn someone_new_gets_the_ais_they_have_free_ones_first() {
        let (mut s, dir) = first_run(&[
            (Codex, ready("gpt-6-luna", None)),
            (Copilot, ready("auto", None)),
            (Groq, Failed(ai::Why::NoKey.say("Add your Groq key"))),
            (Anthropic, ready("claude-haiku-5-5", None)),
        ]);
        assert_eq!(s.listed(), [Copilot, Codex]);
        // One that's charged per use is offered, never added by itself.
        assert_eq!(s.found(), [Anthropic]);
        // It's over for good: kept in the file, and an AI taken off stays off.
        let saved = Preferences::load(&dir.path().join("preferences.json")).unwrap();
        assert!(!saved.find_ais && saved.ais.len() == 2);
        s.remove_ai(Copilot);
        s.finding = vec![Copilot];
        s.looked(Copilot);
        assert_eq!(s.listed(), [Codex]);
        assert_eq!(s.found(), [Copilot, Anthropic]);
    }
    #[test]
    fn an_app_thats_signed_out_is_offered_and_a_missing_one_isnt() {
        let (s, _dir) = first_run(&[
            (Codex, Failed(ai::Why::SignedOut.say("Sign in to Codex"))),
            (
                Copilot,
                Failed(ai::Why::Missing.say("Install the GitHub Copilot CLI")),
            ),
            (
                OpenRouter,
                Failed(ai::Why::SignedOut.say("Sign in to OpenRouter")),
            ),
        ]);
        assert!(s.listed().is_empty() && !s.settings.find_ais);
        assert_eq!(s.found(), [Codex]);
        assert!(s.route().is_err());
    }
    #[test]
    fn the_last_ai_can_go_and_the_list_stays_empty() {
        let (mut s, dir) = first_run(&[(Codex, ready("gpt-6-luna", None))]);
        s.remove_ai(Codex);
        assert!(s.listed().is_empty());
        assert_eq!(
            s.route().err().map(|e| e.words),
            Some("Add an AI on the AI page")
        );
        assert!(s.route().is_err_and(|e| e.why.settings()));
        let saved = Preferences::load(&dir.path().join("preferences.json")).unwrap();
        assert!(saved.ais.is_empty() && !saved.find_ais);
    }
    /// The button stays in place while it looks, so it can be pressed again: that does nothing.
    #[test]
    fn checking_twice_starts_one_search() {
        let (mut s, _dir) =
            first_run(&[(Codex, Failed(ai::Why::SignedOut.say("Sign in to Codex")))]);
        s.finding = vec![Copilot];
        s.check_computer();
        assert_eq!(s.finding, [Copilot]);
        assert!(!s.settings.find_ais);
    }
    #[test]
    fn search_finds_by_name_company_and_price() {
        let find =
            |t: &str| -> Vec<Kind> { Kind::ALL.into_iter().filter(|k| fits(*k, t)).collect() };
        assert_eq!(find("").len(), Kind::ALL.len());
        assert_eq!(find("grok"), [Kind::Xai]);
        assert_eq!(find(" CLAUDE "), [Anthropic, AnthropicSignIn]);
        assert_eq!(find("google"), [Kind::Gemini, Kind::Antigravity]);
        assert!(find("free").iter().all(|k| k.offer() == Offer::Free));
        assert_eq!(find("free").len(), 5);
        assert_eq!(find("pay per use").last(), Some(&Compatible));
        assert!(find("nothing like this").is_empty());
    }
}
