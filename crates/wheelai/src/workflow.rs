use super::*;
use crate::panel::Mode;
use std::sync::atomic::Ordering;
impl State {
    pub fn display(&mut self, mode: Mode) {
        let Some(overlay) = &self.overlay else { return };
        let keys = matches!(mode, Mode::Wheel | Mode::Input(_));
        let actions = self
            .settings
            .wheel
            .iter()
            .map(|id| (id.clone(), self.settings.name(id)))
            .collect();
        let list = self.settings.list;
        let appearance = self.settings.appearance.clone();
        let shift = match &mode {
            Mode::Floating => (-190., -190.),
            _ => (-220., -220.),
        };
        overlay.update(move |panel, tx| {
            tx.animated();
            panel.actions = actions;
            panel.mode = mode;
            panel.list = list;
            panel.appearance = appearance;
            panel.at = 0;
            panel.input = TextEdit::new("")
        });
        overlay.set_placement(Some(OverlayPlacement::AtPointer { offset: shift }));
        overlay.show();
        if keys {
            overlay.request_keys()
        } else {
            overlay.release_keys()
        }
    }
    pub fn wheel(&mut self) {
        self.notification = None;
        self.display(Mode::Wheel)
    }
    fn hide(&mut self) {
        if let Some(o) = &self.overlay {
            o.release_keys();
            o.update(|p, _| p.input = TextEdit::new(""));
            o.hide()
        }
        self.notification = None;
        self.floating_visible = false;
    }
    fn message(&mut self, msg: &str) {
        self.status = msg.into();
        self.notification = Some(Instant::now() + Duration::from_secs(4));
        self.display(Mode::Message(msg.into()))
    }
    pub fn dismiss_button(&mut self) {
        self.hide();
        self.suppressed = true;
    }
    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.store(true, Ordering::Release)
        }
        self.status.clear();
        self.pending = None;
        self.marker = None;
        self.undo = None;
        self.undo_demo = None;
        self.demo = false;
        self.hide();
    }
    pub fn toggle_pause(&mut self) {
        self.cancel();
        self.paused = !self.paused;
        self.message(if self.paused {
            "WheelAI paused"
        } else {
            "WheelAI resumed"
        })
    }
    pub fn activate(&mut self, id: &str) {
        if self.paused || self.job.is_some() {
            return;
        }
        self.cancel();
        match wheelai_platform::capture(&self.settings.excluded).and_then(Transaction::begin) {
            Ok(tx) => {
                self.pending = Some(tx);
                if id == "wheel" {
                    self.wheel()
                } else {
                    self.run(id, "")
                }
            }
            Err(e) => self.message(e),
        }
    }
    pub fn run(&mut self, id: &str, input: &str) {
        if self.paused || self.job.is_some() {
            return;
        }
        if input.is_empty()
            && (id == "custom" || id == "translate" && self.settings.language.is_empty())
        {
            self.display(Mode::Input(id.into()));
            return;
        }
        if let Err(e) = self.settings.instruction(id, input) {
            self.cancel();
            self.message(e);
            return;
        }
        if !self.demo
            && !self
                .pending
                .as_ref()
                .is_some_and(|t| t.current() && t.text() == ai::SAMPLE)
        {
            self.cancel();
            self.message(ai::BLOCKED);
            return;
        }
        self.start_sample(id, input)
    }
    pub fn sample(&mut self) {
        if self.job.is_some() || self.paused {
            return;
        }
        self.cancel();
        self.demo = true;
        self.start_sample("rephrase", "")
    }
    fn start_sample(&mut self, id: &str, input: &str) {
        if self.demo && self.practice.text != ai::SAMPLE {
            self.cancel();
            self.message("Reset the practice sample first");
            return;
        }
        if !wheelai_core::ACTIONS[2..].iter().any(|a| a.0 == id) || id == "custom" {
            self.cancel();
            self.message(ai::BLOCKED);
            return;
        }
        let token = Arc::new(AtomicBool::new(false));
        self.job = Some(token.clone());
        self.notification = None;
        self.status = "Codex is rewriting the fixed sample…".into();
        self.display(Mode::Busy);
        let h = self.handle();
        let action = id.to_owned();
        let language = if input.is_empty() {
            self.settings.language.clone()
        } else {
            input.to_string()
        };
        std::thread::spawn(move || {
            let answer = ai::practice(&action, &language, &token);
            h.update(move |s, _| {
                if !s.job.as_ref().is_some_and(|j| Arc::ptr_eq(j, &token)) {
                    return;
                }
                s.job = None;
                let tx = s.pending.take();
                let demo = std::mem::take(&mut s.demo);
                let answer = match answer {
                    Ok(a) => a,
                    Err(e) => {
                        s.message(e);
                        return;
                    }
                };
                if demo {
                    if s.practice.text != ai::SAMPLE {
                        s.message("Practice text changed");
                        return;
                    }
                    s.practice = TextEdit::new(&answer);
                    s.undo_demo = Some((
                        answer,
                        Instant::now() + Duration::from_secs(s.settings.undo_seconds),
                    ));
                } else if let Some(tx) = tx {
                    match tx.apply(&answer, s.settings.undo_seconds) {
                        Ok(u) => s.undo = Some(u),
                        Err(e) => {
                            s.message(e);
                            return;
                        }
                    }
                } else {
                    return;
                }
                s.status = "Sample updated".into();
                s.display(Mode::Done)
            });
        });
    }
    pub fn restore(&mut self) {
        self.hide();
        if let Some((answer, expires)) = self.undo_demo.take() {
            if answer == self.practice.text && Instant::now() < expires {
                self.practice = TextEdit::new(ai::SAMPLE);
                self.status = "Restored".into()
            } else {
                self.message("Practice draft changed or expired")
            }
        }
        if let Some(u) = self.undo.take() {
            if u.expired() {
                return;
            }
            if let Err(e) = u.restore() {
                self.status = e.into();
                self.display(Mode::Recover);
                self.notification = Some(Instant::now() + Duration::from_secs(4))
            } else {
                self.status = "Restored".into()
            }
        }
    }
    pub fn tick(&mut self) -> bool {
        if self.recording_timeout() {
            return true;
        }
        if self.notification.is_some_and(|t| Instant::now() >= t)
            || self.undo.as_ref().is_some_and(Undo::expired)
            || self
                .undo_demo
                .as_ref()
                .is_some_and(|u| Instant::now() >= u.1)
        {
            self.cancel();
            return true;
        }
        if self.pending.as_ref().is_some_and(|tx| !tx.current()) {
            self.cancel();
            self.message("Selection changed. Rewrite cancelled.");
            return true;
        }
        if self.paused
            || self.editor.busy()
            || !self.settings.floating
            || !self.settings.onboarding_done
            || self.job.is_some()
            || self.undo.is_some()
            || self.pending.is_some()
            || self.notification.is_some()
            || self.demo
            || self.undo_demo.is_some()
        {
            return false;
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
        false
    }
}
