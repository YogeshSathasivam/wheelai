//! Restarting, by hand or into an update once nobody would notice, and coming back as before:
//! still paused, and with the window still closed. `restart.json`, beside the preferences,
//! carries that from one run to the next (`Handover`).
use super::*;
use wheelai_core::Handover;

/// How long nobody has touched the keyboard or mouse before WheelAI restarts by itself.
const AWAY: Duration = Duration::from_secs(120);

impl State {
    /// Restarts into an update that's waiting, once nobody would notice.
    pub(crate) fn restart_when_away(&mut self) {
        if !supported() {
            return;
        }
        let Some(version) = self.quiet_update() else {
            return;
        };
        if wheelai_platform::idle() < AWAY {
            return;
        }
        // Tried once: if this version comes back instead, Restart stays for the person.
        self.restarted_for = Some(version);
        // Without the note, the next run couldn't tell it was tried.
        if self.leave_note() {
            self.reopen();
        }
    }
    /// The update to restart into, while nothing is showing, running or half done.
    fn quiet_update(&self) -> Option<String> {
        let Update::Ready(version) = &self.update else {
            return None;
        };
        let wanted = self.settings.auto_update
            && self.settings.onboarding_done
            && self.restarted_for.as_ref() != Some(version);
        let showing = self.window_shown() || self.stage != Stage::Hidden || self.carrying();
        let running = self.job.is_some()
            || self.pending.is_some()
            || !self.finding.is_empty()
            || self
                .links
                .iter()
                .any(|l| matches!(l, providers::Link::SigningIn));
        // What's typed in a closed window is still there when it opens again.
        let half_done = self.form.is_some()
            || self.prompt_for.is_some()
            || self.key.kind.is_some()
            || self.editor.busy();
        (wanted && !showing && !running && !half_done).then(|| version.clone())
    }
    fn window_shown(&self) -> bool {
        self.app.as_ref().is_some_and(|h| h.is_visible())
    }
    /// When an update that's waiting starts, for Home.
    pub fn update_starts(&self) -> &'static str {
        let tried =
            matches!(&self.update, Update::Ready(v) if self.restarted_for.as_ref() == Some(v));
        if self.settings.auto_update && !tried {
            "It starts by itself while you're away, or restart now."
        } else {
            "Restart WheelAI to start using it."
        }
    }
    /// Quits and opens WheelAI again once this process has gone, on the new version if one is
    /// waiting.
    pub fn restart(&mut self) {
        self.leave_note();
        if !self.reopen() {
            const WORDS: &str = "Couldn't restart. Quit and open WheelAI again.";
            self.status = WORDS.into();
            self.message(WORDS)
        }
    }
    /// Quits and has WheelAI opened again. False when nothing could be started to open it, and
    /// then it doesn't quit.
    fn reopen(&mut self) -> bool {
        // The new version installs itself once this copy closes, then opens.
        #[cfg(windows)]
        if matches!(self.update, Update::Ready(_)) {
            let started = win::apply(true);
            if started {
                self.wind_down();
                self.handle().quit()
            }
            return started;
        }
        #[cfg(target_os = "macos")]
        if let Some(app) = bundle() {
            // With its window closed it comes back behind the app in use, which keeps the keyboard.
            let how = if self.window_shown() { "-a" } else { "-ga" };
            let started = Command::new("/bin/sh")
                .args([
                    "-c",
                    "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$2\" \"$0\"",
                ])
                .arg(&app)
                .arg(std::process::id().to_string())
                .arg(how)
                .spawn()
                .is_ok();
            if started {
                self.wind_down();
                self.handle().quit()
            }
            return started;
        }
        self.wind_down();
        self.handle().relaunch();
        true
    }
    /// Where the note for the next run goes, unless the preferences can't be used.
    fn note_file(&self) -> Option<PathBuf> {
        Some(self.location.as_ref()?.with_file_name("restart.json"))
    }
    /// Leaves the note for the next run. False when it couldn't be written.
    fn leave_note(&self) -> bool {
        let update = match &self.update {
            Update::Ready(v) => Some(v.clone()),
            _ if self.updated => Some(VERSION.into()),
            _ => self.restarted_for.clone(),
        };
        let note = Handover::new(ai::now(), self.paused, !self.window_shown(), update);
        self.note_file()
            .is_some_and(|path| note.save(&path).is_ok())
    }
    /// Takes up where the run before a restart left off. Returns whether its window was closed.
    pub(crate) fn read_note(&mut self) -> bool {
        let Some(path) = self.note_file() else {
            return false;
        };
        let Some(note) = Handover::load(&path) else {
            return false;
        };
        let fresh = note.fresh(ai::now());
        self.paused = fresh && note.paused;
        match &note.update {
            Some(v) if v == VERSION => self.updated = true,
            other => self.restarted_for = other.clone(),
        }
        if note.update.is_some() {
            // Only the update still matters; opened again by hand, WheelAI starts as usual.
            let _ = Handover::new(0, false, false, note.update).save(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
        fresh && note.closed
    }
    /// Home has said which version WheelAI is on now, so the next time it doesn't.
    pub(crate) fn forget_update(&mut self) {
        if std::mem::take(&mut self.updated)
            && let Some(path) = self.note_file()
        {
            let _ = std::fs::remove_file(path);
        }
    }
    /// On Windows a verified update installs as WheelAI quits, so the next launch runs it, as
    /// on macOS where it's already in place. Runs at most once, after a restart's own install.
    pub fn finish_update(&self) {
        #[cfg(windows)]
        if matches!(self.update, Update::Ready(_)) {
            win::apply(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_tests::scratch_state;

    fn waiting() -> (State, tempfile::TempDir) {
        let (mut s, dir) = scratch_state();
        s.settings.onboarding_done = true;
        s.update = Update::Ready("9.9.9".into());
        (s, dir)
    }
    #[test]
    fn it_restarts_by_itself_only_when_nobody_would_notice() {
        let (mut s, _dir) = waiting();
        assert_eq!(s.quiet_update(), Some("9.9.9".into()));
        for stage in [
            Stage::Floating,
            Stage::Picking,
            Stage::Busy,
            Stage::Done,
            Stage::Result,
            Stage::Note,
            Stage::Fix,
            Stage::Updating,
        ] {
            s.stage = stage;
            assert_eq!(s.quiet_update(), None, "during {stage:?}");
        }
        type Change = fn(&mut State);
        let not_now: [(&str, Change); 10] = [
            ("switched off", |s| s.settings.auto_update = false),
            ("setting up", |s| s.settings.onboarding_done = false),
            ("tried already", |s| s.restarted_for = Some("9.9.9".into())),
            ("nothing waiting", |s| s.update = Update::Current),
            ("an action runs", |s| s.job = Some(Default::default())),
            ("signing in", |s| s.links[0] = providers::Link::SigningIn),
            ("looking for AIs", |s| s.finding = vec![ai::Kind::Codex]),
            ("an action being made", |s| {
                s.create_action(action_form::Origin::Library)
            }),
            ("a prompt being edited", |s| s.open_prompt("friendly")),
            ("a key being pasted", |s| s.ask_key(ai::Kind::Groq)),
        ];
        for (why, change) in not_now {
            let (mut s, _dir) = waiting();
            change(&mut s);
            assert_eq!(s.quiet_update(), None, "{why}");
        }
        // A later version gets its own try.
        let (mut s, _dir) = waiting();
        s.restarted_for = Some("9.9.8".into());
        assert!(s.quiet_update().is_some());
    }
    /// Another run of WheelAI over the same settings.
    fn next(s: &State) -> State {
        let (mut again, _) = scratch_state();
        again.location = s.location.clone();
        again
    }
    #[test]
    fn it_comes_back_as_it_was_and_only_after_a_restart() {
        let (mut s, _dir) = scratch_state();
        s.paused = true;
        assert!(s.leave_note());
        let mut back = next(&s);
        assert!(back.read_note(), "the window stays closed");
        assert!(back.paused);
        assert!(!s.note_file().unwrap().exists());
        // Quit and opened by hand, it starts as usual.
        let mut later = next(&s);
        assert!(!later.read_note() && !later.paused);
        // So does one opened long after a restart that never finished.
        let path = s.note_file().unwrap();
        Handover::new(1, true, true, None).save(&path).unwrap();
        assert!(!later.read_note() && !later.paused);
    }
    #[test]
    fn an_update_that_did_not_take_is_not_tried_again() {
        let (s, _dir) = waiting();
        assert!(s.leave_note());
        for _ in 0..2 {
            let mut same = next(&s);
            same.settings.onboarding_done = true;
            same.read_note();
            same.update = Update::Ready("9.9.9".into());
            assert_eq!(same.quiet_update(), None);
            assert!(!same.updated);
        }
    }
    #[test]
    fn home_says_once_that_it_updated() {
        let (mut s, _dir) = scratch_state();
        s.update = Update::Ready(VERSION.into());
        assert!(s.leave_note());
        // Until the window has been open, through any restart in between.
        let mut new = next(&s);
        new.read_note();
        assert!(new.updated && new.restarted_for.is_none());
        assert!(new.leave_note());
        let mut new = next(&s);
        new.read_note();
        assert!(new.updated);
        new.forget_update();
        let mut after = next(&s);
        after.read_note();
        assert!(!after.updated);
    }
}
