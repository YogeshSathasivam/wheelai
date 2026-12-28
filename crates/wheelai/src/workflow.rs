//! The rewrite flow: capture, choose, rewrite, replace and undo.
use super::*;
use crate::panel::{Choices, Mode};
use std::sync::atomic::Ordering;
use wheelai_core::{Edit, Outcome, Start};

/// Text selected in WheelAI's own "Try it" field, which stands in for another app's selection.
pub struct Local {
    start: usize,
    original: String,
}
#[cfg(test)]
impl Local {
    pub fn new(start: usize, original: &str) -> Self {
        Self {
            start,
            original: original.into(),
        }
    }
}
pub struct LocalUndo {
    start: usize,
    answer: String,
    original: String,
    expiry: Instant,
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Stage {
    Hidden,
    Floating,
    Picking,
    Busy,
    Done,
    /// A result waiting to be copied.
    Result,
    Note,
    /// A message with a step that solves it, shown long enough to take it.
    Fix,
    /// An update on its way, shown until it's done or hidden.
    Updating,
}
/// Actions allowed to drop details, as a summary does. They still cannot invent any.
/// How asking the AIs went.
#[derive(Default)]
struct Asked {
    /// The answer and the AI it's from.
    answer: Option<(Edit, ai::Kind)>,
    errors: Vec<(ai::Kind, ai::Fault)>,
    /// Each AI tried, how it went and how long it took: numbers for the Insights page.
    tries: Vec<(ai::Kind, Result<(), ai::Why>, u64)>,
}
/// Asks each AI in turn until one answers. Only an AI that never answered hands over to the
/// next; a rejected answer is final.
fn ask_each<M>(
    route: &[(ai::Kind, M)],
    ask: impl Fn(ai::Kind, &M) -> Result<Edit, ai::Fault>,
) -> Asked {
    let mut asked = Asked::default();
    for (kind, model) in route {
        let began = Instant::now();
        let reply = ask(*kind, model);
        let ms = began.elapsed().as_millis() as u64;
        let how = reply.as_ref().map(|_| ()).map_err(|e| e.why);
        asked.tries.push((*kind, how, ms));
        match reply {
            Ok(a) => {
                asked.answer = Some((a, *kind));
                break;
            }
            Err(e) => {
                asked.errors.push((*kind, e));
                if !e.why.handover() {
                    break;
                }
            }
        }
    }
    asked
}
impl State {
    pub fn display(&mut self, mode: Mode) {
        self.present(mode, false)
    }
    /// Shows `mode`, taking the keyboard while the user picks, or when `hold`.
    fn present(&mut self, mode: Mode, hold: bool) {
        let stage = match mode {
            Mode::Floating => Stage::Floating,
            Mode::Wheel | Mode::Input(_) => Stage::Picking,
            Mode::Busy(..) => Stage::Busy,
            Mode::Done(..) => Stage::Done,
            Mode::Copy(_) | Mode::Failed(..) => Stage::Result,
            Mode::Message(_, Some(_)) => Stage::Fix,
            Mode::Updating(_) => Stage::Updating,
            _ => Stage::Note,
        };
        let before = std::mem::replace(&mut self.stage, stage);
        let fresh = before == Stage::Hidden || stage == Stage::Floating;
        self.since = Instant::now();
        let keys = stage == Stage::Picking || hold;
        let input = matches!(mode, Mode::Input(_));
        let choices = Choices::of(&self.settings, |id| self.blurb(id));
        let own = crate::ui::own_icons(&self.settings);
        let list = self.settings.list;
        let appearance = self.settings.appearance.clone();
        let recent = self.settings.recent_languages.clone();
        let undo = self.settings.undo_seconds;
        if let Mode::Done(_, cheer) = &mode {
            self.tried = true;
            self.cheered = *cheer
        }
        self.busy_phase = 0;
        let undo_left = matches!(mode, Mode::Done(..))
            .then(|| rune::LiveText::new(crate::status::undo_words(undo)));
        self.undo_left = undo_left.clone();
        let Some(overlay) = self.hand_over(before) else {
            return;
        };
        let edge = self.side();
        overlay.update(move |panel, tx| {
            tx.animated();
            panel.edge = edge;
            panel.away = false;
            if fresh {
                panel.at = 0;
                panel.turn = 0.;
            }
            panel.offer(choices);
            panel.own = own;
            panel.phase = 0;
            panel.mode = mode;
            panel.list = list;
            panel.appearance = appearance;
            panel.recent = recent;
            panel.search_for("");
            panel.undo =
                matches!(panel.mode, Mode::Done(..)).then(|| crate::status::undo_track(undo));
            panel.undo_left = undo_left;
            if input {
                tx.focus("instruction", true)
            }
        });
        overlay.show();
        if keys {
            wheelai_platform::note_keys();
            overlay.request_keys()
        } else {
            overlay.release_keys();
            wheelai_platform::return_keys()
        }
    }
    /// What an action does, for the wheel: a saved action's instruction, or a built-in's rewritten
    /// prompt, so the tag never describes a prompt that's no longer used. Translate keeps naming
    /// its language.
    pub(crate) fn blurb(&self, id: &str) -> String {
        let s = &self.settings;
        let own = s
            .saved
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.instruction.as_str())
            .or_else(|| {
                (id != "translate" && s.edited(id))
                    .then(|| s.prompt(id))
                    .flatten()
            });
        crate::reaction::blurb(id, &s.language, own)
    }
    /// What changed and how Orbit celebrates it, from the text before and after, and which AI
    /// stood in when it wasn't the usual one.
    fn done(&self, before: &str, after: &str, via: Option<ai::Kind>) -> Mode {
        let (id, language) = &self.doing;
        let mut what = crate::reaction::summary(id, language, before, after);
        if let Some(k) = via {
            what = format!("{what} · via {}", k.short())
        }
        Mode::Done(what, crate::reaction::cheer(id, crate::reaction::seed()))
    }
    pub fn wheel(&mut self) {
        self.display(Mode::Wheel)
    }
    pub fn hide(&mut self) {
        self.fade_shown();
        self.stage = Stage::Hidden;
        self.floating_visible = false;
    }
    pub fn message(&mut self, msg: &str) {
        self.display(Mode::Message(msg.into(), crate::status::Fix::of(msg)))
    }
    /// Says why the wheel can't open, holding the keyboard: the user expects the wheel and may
    /// already be pressing Return or a digit, which would otherwise type over their selection.
    fn refuse(&mut self, msg: &str) {
        self.present(Mode::Message(msg.into(), crate::status::Fix::of(msg)), true)
    }
    /// Says why no AI took the action.
    fn failed(&mut self, e: ai::Fault) {
        let fix = e.why.settings().then_some(crate::status::Fix::Ai);
        self.display(Mode::Message(e.words.into(), fix))
    }
    /// Takes the step a message offered.
    pub fn fix(&mut self, fix: crate::status::Fix) {
        self.hide();
        match fix {
            crate::status::Fix::Ai => self.open_tab(Tab::Ai),
            crate::status::Fix::Access => self.ask_trust(),
            crate::status::Fix::Resume => self.toggle_pause(),
            crate::status::Fix::Restart => self.restart(),
        }
    }
    pub fn dismiss_button(&mut self) {
        self.hide();
        self.suppressed = true;
    }
    /// Stops any request and forgets every pending selection, undo and result.
    pub fn cancel(&mut self) {
        // A run still under way, or a result never copied, ends here.
        self.count_end(Outcome::Cancelled, None);
        if let Some(job) = self.job.take() {
            job.store(true, Ordering::Release)
        }
        self.pending = None;
        self.local = None;
        self.marker = None;
        self.undo = None;
        self.local_undo = None;
        self.hide();
    }
    pub fn toggle_pause(&mut self) {
        self.cancel();
        self.paused = !self.paused;
        self.update_menu();
        self.message(if self.paused {
            "WheelAI paused"
        } else {
            "WheelAI resumed"
        })
    }
    /// Starts from a shortcut or the floating button (`from`): the Try it field when it holds a
    /// selection, else the front app.
    pub fn activate(&mut self, id: &str, from: Start) {
        if self.paused || self.job.is_some() {
            return;
        }
        // Not set up yet: the step that's left, not an error.
        if self.needs_setup() {
            return self.open_tab(Tab::Home);
        }
        self.cancel();
        let (start, end) = self.scratch.range();
        if self.scratch.focused && start < end {
            self.local = Some(Local {
                start,
                original: self.scratch.text[start..end].to_string(),
            })
        } else {
            match wheelai_platform::capture(&self.settings.excluded).and_then(Transaction::begin) {
                Ok(tx) => self.pending = Some(tx),
                Err(e) if id == "wheel" => return self.refuse(e),
                Err(e) => return self.message(e),
            }
        }
        self.count_began(id, from);
        if id == "wheel" {
            self.prewarm();
            self.wheel()
        } else {
            // Its app starts while the selection's formatting is copied.
            self.prewarm();
            self.run(id, "")
        }
    }
    /// The floating button opens the wheel.
    pub fn press_button(&mut self) {
        self.activate("wheel", Start::Floating)
    }
    /// While the user picks an action or types an instruction, the AI that will run it gets
    /// ready.
    fn prewarm(&self) {
        if let Some((kind, _)) = self.route().ok().and_then(|r| r.into_iter().next()) {
            ai::prewarm(kind)
        }
    }
    fn selection(&self) -> Option<String> {
        self.local
            .as_ref()
            .map(|l| l.original.clone())
            .or_else(|| self.pending.as_ref().map(|t| t.text().to_string()))
    }
    pub fn run(&mut self, id: &str, input: &str) {
        if self.paused || self.job.is_some() {
            return;
        }
        let Some(text) = self.selection() else {
            return self.message("Select some text first");
        };
        if input.is_empty() && id == "translate" && self.settings.language.is_empty() {
            self.prewarm();
            return self.display(Mode::Input(id.into()));
        }
        let instruction = match self.settings.instruction(id, input) {
            Ok(i) => i,
            Err(e) => {
                self.cancel();
                return self.message(e);
            }
        };
        self.note_doing(id, input.trim());
        let route = match self.route() {
            Ok(r) => r,
            Err(e) => {
                self.cancel();
                return self.failed(e);
            }
        };
        self.count_start(&text);
        if let Some(t) = &mut self.pending {
            t.choose()
        }
        let token = Arc::new(AtomicBool::new(false));
        self.job = Some(token.clone());
        let name = self.settings.name(id);
        self.display(Mode::Busy(id.to_string(), name));
        let h = self.handle();
        let shrink = wheelai_core::condenses(id);
        // The bubble gave the keyboard back, so the app can now copy its selection, formatting
        // and all. Off the main thread, as an app may take its time.
        let pending = self.pending.take();
        std::thread::spawn(move || {
            let mut rich = None;
            if let Some(mut tx) = pending {
                rich = tx.rich();
                let token = token.clone();
                h.update(move |s, _| {
                    if s.running(&token) {
                        s.pending = Some(tx)
                    }
                });
            }
            let asked = ask_each(&route, |kind, model| {
                ai::rewrite(
                    kind,
                    model,
                    &instruction,
                    &text,
                    rich.as_ref(),
                    shrink,
                    &token,
                )
            });
            let formatted = rich.is_some();
            h.update(move |s, _| s.answered(asked, formatted, &token));
        });
    }
    /// Remembers what's running, to say what changed once it's done. A language typed for
    /// Translate joins the recent ones.
    fn note_doing(&mut self, id: &str, typed: &str) {
        let language = match (id, typed) {
            ("translate", "") => self.settings.language.clone(),
            ("translate", typed) => typed.to_string(),
            _ => String::new(),
        };
        self.doing = (id.to_string(), language);
        if id == "translate" && !typed.is_empty() {
            let mut p = self.settings.clone();
            p.used_language(typed);
            if p != self.settings {
                let _ = self.commit(p);
            }
        }
    }
    /// What the AIs asked for the action `token` belongs to came back with. Unless it was
    /// cancelled meanwhile, the answer goes in or the reason shows.
    fn answered(&mut self, asked: Asked, formatted: bool, token: &Arc<AtomicBool>) {
        let failed = asked
            .answer
            .is_none()
            .then(|| providers::last_word(&asked.errors));
        for (kind, e) in asked.errors.into_iter().filter(|(_, e)| e.why.handover()) {
            self.rest(kind, e.why)
        }
        self.count_ais(&asked.tries);
        if !self.running(token) {
            return;
        }
        self.job = None;
        if let Some((a, by)) = asked.answer {
            if formatted && a.html.is_none() {
                return self.unkept(a.text);
            }
            // Say which AI stood in, so a backup at work is never a surprise.
            let via = (self.preferred() != Some(by)).then_some(by);
            self.finish(a, via)
        } else if let Some(e) = failed {
            self.count_failed(e.why);
            self.pending = None;
            self.local = None;
            self.failed(e)
        }
    }
    /// Whether the action `token` belongs to is still the one under way.
    fn running(&self, token: &Arc<AtomicBool>) -> bool {
        self.job.as_ref().is_some_and(|j| Arc::ptr_eq(j, token))
    }
    /// The AI damaged the formatting twice: the text stays as it was, and the words can be copied.
    fn unkept(&mut self, words: String) {
        let app = self.pending.take().and_then(|t| t.source().cloned());
        self.keep_result(&words.as_str().into(), app.as_ref(), false);
        self.count_offered(&words);
        self.display(Mode::Failed("Couldn't keep the formatting".into(), words))
    }
    fn finish(&mut self, edit: Edit, via: Option<ai::Kind>) {
        let answer = edit.text.clone();
        let seconds = self.settings.undo_seconds;
        let expiry = Instant::now() + Duration::from_secs(seconds);
        if let Some(Local { start, original }) = self.local.take() {
            let end = start + original.len();
            if self.scratch.text.get(start..end) != Some(original.as_str()) {
                self.count_end(Outcome::Cancelled, None);
                return self.message("Text changed. Original kept.");
            }
            self.scratch.set_selection(start, end);
            self.scratch.insert(&answer);
            self.scratch.set_selection(start, start + answer.len());
            let done = self.done(&original, &answer, via);
            self.count_end(Outcome::Replaced, Some(&answer));
            self.local_undo = Some(LocalUndo {
                start,
                answer,
                original,
                expiry,
            });
            return self.display(done);
        }
        let Some(tx) = self.pending.take() else {
            self.count_end(Outcome::Cancelled, None);
            return self.hide();
        };
        let app = tx.source().cloned();
        if !tx.writable() {
            self.keep_result(&edit, app.as_ref(), false);
            self.count_offered(&answer);
            return self.display(Mode::Copy(answer));
        }
        let done = self.done(tx.text(), &answer, via);
        // The app may take seconds to show the edit, so this waits elsewhere, and the bubble
        // stays as it is. Nothing else starts meanwhile, and once written there's no stopping it.
        let token = Arc::new(AtomicBool::new(false));
        self.job = Some(token.clone());
        let h = self.handle();
        wheelai_platform::return_keys();
        std::thread::spawn(move || {
            let placed = if token.load(Ordering::Acquire) {
                Err("Cancelled")
            } else {
                tx.apply(&edit, seconds)
            };
            h.update(move |s, _| {
                let mine = s.running(&token);
                if !mine && (placed.is_err() || s.stage != Stage::Hidden || s.job.is_some()) {
                    return;
                }
                s.job = None;
                s.keep_result(&edit, app.as_ref(), placed.is_ok());
                match placed {
                    Ok(u) => {
                        s.count_end(Outcome::Replaced, Some(&answer));
                        s.undo = Some(u);
                        s.display(done)
                    }
                    Err(e) => {
                        s.count_offered(&answer);
                        s.display(Mode::Failed(e.into(), answer))
                    }
                }
            });
        });
    }
    #[cfg(test)]
    pub fn finish_for_test(&mut self, answer: &str) {
        self.finish(answer.into(), None)
    }
    /// After Copy result: the result now lives only on the clipboard.
    pub fn copied(&mut self, ok: bool) {
        if ok {
            self.count_end(Outcome::Copied, None)
        }
        self.cancel();
        if ok {
            self.display(Mode::Copied)
        } else {
            self.message("Couldn't copy. Try again.")
        }
    }
    pub fn restore(&mut self) {
        let had = self.local_undo.is_some() || self.undo.is_some();
        if let Some(u) = self.local_undo.take() {
            let end = u.start + u.answer.len();
            if Instant::now() < u.expiry
                && self.scratch.text.get(u.start..end) == Some(u.answer.as_str())
            {
                self.scratch.set_selection(u.start, end);
                self.scratch.insert(&u.original);
            } else {
                return self.message("Text changed. Undo unavailable.");
            }
        }
        self.hide();
        let kept = self.last_kept();
        let Some(u) = self.undo.take() else {
            if had {
                self.count_undone()
            }
            return;
        };
        let h = self.handle();
        wheelai_platform::return_keys();
        std::thread::spawn(move || {
            let back = u.restore();
            h.update(move |s, _| match back {
                Ok(()) => {
                    s.count_undone();
                    if let Some(id) = kept {
                        s.forget_result(id)
                    }
                }
                // Something newer may be showing by now.
                Err(e) if s.stage == Stage::Hidden => s.message(e),
                Err(_) => {}
            });
        });
    }
    pub fn tick(&mut self) -> bool {
        self.show_glyph();
        self.save_usage(false);
        self.restart_when_away();
        if self.tend_history() {
            return true;
        }
        if self.recording_timeout() {
            return true;
        }
        self.watch_ai();
        if self.track_first_run() {
            return true;
        }
        // Orbit's reply to a tap shows for a few seconds, then it goes back to how WheelAI is.
        if self
            .boop_at
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(4))
        {
            self.boop_at = None;
            return true;
        }
        let shown = self.since.elapsed();
        let expired = match self.stage {
            Stage::Done => shown >= Duration::from_secs(self.settings.undo_seconds),
            Stage::Note => shown >= Duration::from_millis(3200),
            Stage::Fix => shown >= Duration::from_secs(7),
            Stage::Result => shown >= Duration::from_secs(15),
            Stage::Picking => shown >= Duration::from_secs(45),
            _ => false,
        };
        if expired && !self.carrying() {
            self.cancel();
            return true;
        }
        self.move_words(shown);
        if self.stop_if_changed() {
            return true;
        }
        if self.stage == Stage::Hidden {
            self.say_update()
        }
        self.watch_selection();
        false
    }
    /// The busy capsule's words move on the longer an action takes, and Undo's count down.
    fn move_words(&mut self, shown: Duration) {
        if self.stage == Stage::Busy {
            let phase = crate::reaction::busy_phase(shown.as_secs_f32());
            if phase != self.busy_phase
                && let Some(o) = self.shown().cloned()
            {
                self.busy_phase = phase;
                o.update(move |p, tx| {
                    tx.animated();
                    p.phase = phase
                })
            }
        }
        if let (Stage::Done, Some(left)) = (self.stage, &self.undo_left) {
            let total = Duration::from_secs(self.settings.undo_seconds);
            let rest = total.saturating_sub(shown).as_millis().div_ceil(1000) as u64;
            left.set(crate::status::undo_words(rest.max(1)));
        }
    }
    /// Clicking elsewhere or editing the text closes the wheel; during a rewrite it cancels.
    /// Returns whether it did.
    fn stop_if_changed(&mut self) -> bool {
        let stopped = self
            .pending
            .as_ref()
            .filter(|_| matches!(self.stage, Stage::Picking | Stage::Busy))
            .and_then(|t| {
                if t.late() {
                    Some("Took too long. Rewrite cancelled.")
                } else {
                    (!t.current()).then_some("Text changed. Rewrite cancelled.")
                }
            });
        let Some(why) = stopped else { return false };
        let busy = self.stage == Stage::Busy;
        self.cancel();
        if busy {
            self.message(why)
        }
        true
    }
    /// Shows the floating button once a selection has stood still for the delay in Settings.
    fn watch_selection(&mut self) {
        if self.paused
            || self.editor.busy()
            || !self.settings.floating
            || !self.settings.onboarding_done
            || !matches!(
                self.stage,
                Stage::Hidden | Stage::Floating | Stage::Updating
            )
        {
            return;
        }
        let selection = if wheelai_platform::dragging() {
            None
        } else {
            wheelai_platform::marker(&self.settings.excluded).ok()
        };
        if selection.as_ref() != self.marker.as_ref().map(|m| &m.0) {
            if self.floating_visible {
                self.hide()
            }
            self.suppressed = false;
            self.marker = selection.map(|m| (m, Instant::now()));
        } else if let Some((_, t)) = &self.marker
            && !self.floating_visible
            && !self.suppressed
            && t.elapsed() >= Duration::from_millis(self.settings.delay_ms)
        {
            self.display(Mode::Floating);
            self.floating_visible = true;
        }
    }
}
#[cfg(test)]
mod tests;
