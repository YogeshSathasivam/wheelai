//! Keeping results as actions end, for the History page, in `history.json` on this computer: read
//! at launch, saved a moment after each result, and deleted when History is turned off.
//!
//! This is the only place a result may be saved, and never while History is off or the settings
//! can't be read. Failures here never interrupt an action.
use super::*;
use std::time::SystemTime;
use wheelai_core::{Edit, History, Source, Unread, Written};

/// How long after a result it's saved, so the write never meets the bubble's animation.
const SETTLE: Duration = Duration::from_secs(1);
/// When a failed save is tried again.
const RETRY: Duration = Duration::from_secs(15);
/// How long a row's Copy says Copied.
const COPIED: Duration = Duration::from_secs(2);
/// How many results the page lists at first, and adds with Show more.
pub const PAGE: usize = 20;
const NOT_DELETED: &str = "Couldn't delete history. Try again.";

/// What a warning asks before it deletes anything.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    TurnOff,
    Clear,
    /// Keep results for this many days, fewer than now.
    Days(u64),
    /// Put every setting back and delete everything WheelAI saved, from the Settings page.
    Reset,
}
pub struct Past {
    pub kept: History,
    /// Where it's kept; `None` in previews and when the settings can't be read.
    path: Option<PathBuf>,
    /// Why the file couldn't be used: then nothing is kept or written.
    pub unread: Option<Unread>,
    /// When changes are saved, if there are any.
    due: Option<Instant>,
    /// Whether the last save failed.
    pub failed: bool,
    /// The last result written in place, so Undo can take it back out.
    last: Option<u64>,
    pub search: TextEdit,
    /// The result shown in full.
    pub open: Option<u64>,
    /// How many results the page lists.
    pub shown: usize,
    copied: Option<(u64, Instant)>,
    /// The warning showing, and why its last try failed.
    pub ask: Option<Ask>,
    pub error: Option<&'static str>,
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
/// Where history is kept. On Windows that's the Local folder: Roaming, where the preferences
/// are, can be copied to other computers.
fn file() -> Option<PathBuf> {
    directories::ProjectDirs::from("app", "WheelAI", "WheelAI")
        .map(|p| p.data_local_dir().join("history.json"))
}
fn delete(path: &std::path::Path) -> Result<(), &'static str> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(NOT_DELETED),
        _ => Ok(()),
    }
}
/// Uninstalling takes the history with it.
#[cfg(windows)]
pub fn uninstall() {
    if let Some(p) = file() {
        let _ = delete(&p);
    }
}
impl Past {
    /// Reads the history when the settings could be read; a preview or a test never touches it.
    pub fn load(settings: Option<&Preferences>) -> Self {
        let settings = settings.filter(|_| !snapshot() && !cfg!(test));
        Self::open(settings.and_then(|_| file()), settings)
    }
    fn open(path: Option<PathBuf>, settings: Option<&Preferences>) -> Self {
        let on = settings.is_some_and(|p| p.keep_history);
        let (kept, unread) = match path.as_deref() {
            Some(p) if on => match History::load(p) {
                Ok(h) => (h, None),
                Err(e) => (History::default(), Some(e)),
            },
            // Off means nothing is stored, whatever left a file behind.
            Some(p) => {
                let _ = delete(p);
                Default::default()
            }
            None => Default::default(),
        };
        Self {
            kept,
            path,
            unread,
            due: None,
            failed: false,
            last: None,
            search: TextEdit::new(""),
            open: None,
            shown: PAGE,
            copied: None,
            ask: None,
            error: None,
        }
    }
    /// Saves now, taking the file away when nothing is left in it. A failure is tried again later.
    fn save(&mut self) {
        let Some(path) = &self.path else {
            self.due = None;
            return;
        };
        let saved = if self.kept.items().is_empty() {
            delete(path)
        } else {
            self.kept.save(path)
        };
        self.failed = saved.is_err();
        self.due = self.failed.then(|| Instant::now() + RETRY)
    }
    /// Deletes every result and the file, or nothing at all.
    fn erase(&mut self) -> Result<(), &'static str> {
        if let Some(p) = &self.path {
            delete(p)?
        }
        self.kept.keep(|_| false);
        (self.unread, self.due, self.failed) = (None, None, false);
        (self.last, self.open, self.shown) = (None, None, PAGE);
        Ok(())
    }
    pub fn copied(&self, id: u64) -> bool {
        self.copied.is_some_and(|c| c.0 == id)
    }
}
impl State {
    /// Whether results are being kept.
    pub fn keeping(&self) -> bool {
        // A preview has no settings file either, but it runs no actions.
        let known = self.location.is_some() || snapshot();
        self.settings.keep_history && known && self.history.unread.is_none()
    }
    /// Keeps a result: `placed` in its app, or offered to copy.
    pub fn keep_result(&mut self, edit: &Edit, app: Option<&Source>, placed: bool) {
        if !self.keeping() {
            return;
        }
        let action = &self.doing.0;
        let id = self.history.kept.add(&Written {
            at: now(),
            action,
            name: &self.settings.name(action),
            app: app.filter(|_| self.settings.count_apps),
            edit,
            placed,
        });
        if placed {
            self.history.last = Some(id)
        }
        self.history.due = Some(Instant::now() + SETTLE)
    }
    /// The result Undo would take back, if it was kept.
    pub fn last_kept(&mut self) -> Option<u64> {
        self.history.last.take()
    }
    /// Removes a result at once: deleted, or undone.
    pub fn forget_result(&mut self, id: u64) {
        if self.history.kept.remove(id) {
            self.history.save();
            if self.history.failed {
                self.status = NOT_DELETED.into()
            }
        }
    }
    /// Removes the results from an app now in Never use in, and returns how many there were.
    pub fn forget_app(&mut self, app: &str) -> usize {
        let gone = self
            .history
            .kept
            .keep(|i| !app.eq_ignore_ascii_case(&i.app) && !app.eq_ignore_ascii_case(&i.app_name));
        if gone > 0 {
            self.history.save()
        }
        gone
    }
    /// Lets old results go and saves what's due; called every tick. Whether the page changed.
    pub fn tend_history(&mut self) -> bool {
        let mut changed =
            self.keeping() && self.history.kept.expire(now(), self.settings.history_days);
        if changed || self.history.due.is_some_and(|t| t <= Instant::now()) {
            let failed = self.history.failed;
            self.history.save();
            changed |= failed != self.history.failed
        }
        if self.history.copied.is_some_and(|c| c.1.elapsed() >= COPIED) {
            self.history.copied = None;
            changed = true
        }
        changed && self.tab == Tab::History
    }
    /// Saves what's due before WheelAI quits.
    pub fn save_history(&mut self) {
        if self.history.due.is_some() {
            self.history.save()
        }
    }
    /// Deletes every result, leaving the switch as it is.
    pub fn clear_history(&mut self) -> Result<(), &'static str> {
        self.history.erase()
    }
    /// The page's switch. Turning it off warns first when there's anything to lose.
    pub fn switch_history(&mut self) {
        if !self.settings.keep_history {
            self.change(|p| p.keep_history = true)
        } else if self.history.kept.items().is_empty() && self.history.unread.is_none() {
            self.answer(Ask::TurnOff)
        } else {
            self.ask(Ask::TurnOff)
        }
    }
    /// How long results are kept. Fewer days warns first when that deletes any.
    pub fn choose_days(&mut self, days: u64) {
        if self.history.kept.older(now(), days) > 0 {
            self.ask(Ask::Days(days))
        } else {
            self.answer(Ask::Days(days))
        }
    }
    pub fn ask(&mut self, ask: Ask) {
        (self.history.ask, self.history.error) = (Some(ask), None);
        self.status.clear()
    }
    pub fn dismiss(&mut self) {
        (self.history.ask, self.history.error) = (None, None)
    }
    /// Does what a warning asked about. A failure leaves everything on, and the warning open
    /// with the reason, so "off" always means nothing is stored.
    pub fn answer(&mut self, ask: Ask) {
        let mut p = self.settings.clone();
        let done = match ask {
            Ask::TurnOff => {
                p.keep_history = false;
                self.history.erase().and_then(|_| self.commit(p))
            }
            Ask::Clear => self.history.erase(),
            Ask::Reset => self.reset(),
            Ask::Days(days) => {
                p.history_days = days;
                self.commit(p).map(|_| {
                    self.history.kept.expire(now(), days);
                    self.history.save()
                })
            }
        };
        match done {
            Ok(()) => {
                self.dismiss();
                self.status = match ask {
                    Ask::TurnOff => "History is off and deleted",
                    Ask::Clear => "History cleared",
                    Ask::Days(_) if self.history.failed => NOT_DELETED,
                    Ask::Days(_) => "Saved",
                    Ask::Reset => "WheelAI is reset",
                }
                .into()
            }
            Err(e) if self.history.ask.is_some() => self.history.error = Some(e),
            Err(e) => self.status = e.into(),
        }
    }
    /// Puts a result on the clipboard, with its formatting when it was kept.
    pub fn copy_result(&mut self, id: u64, tx: &mut rune::Tx) {
        let Some(i) = self.history.kept.items().iter().find(|i| i.id == id) else {
            return;
        };
        let mut content = rune::ClipboardContent::new(i.text.clone());
        if let Some(html) = &i.html {
            content = content.with_html(html.clone())
        }
        tx.copy_rich_then(content, move |s: &mut State, done, _| {
            if done.is_ok() {
                s.history.copied = Some((id, Instant::now()));
                s.status.clear()
            } else {
                s.status = "Couldn't copy. Try again.".into()
            }
        })
    }
    /// Home's note about History was read.
    pub fn history_seen(&mut self) {
        if self.settings.history_note {
            self.change(|p| p.history_note = false)
        }
    }
    /// The window closed: it never opens on History again by itself.
    pub fn leave_history(&mut self) {
        self.dismiss();
        (self.history.open, self.history.shown) = (None, PAGE);
        self.history.search = TextEdit::new("");
        if self.tab == Tab::History {
            self.tab = Tab::Home
        }
    }
}

/// Results to look at in a preview: `wheelai --snap … --scene history`.
#[cfg(any(test, debug_assertions))]
pub fn preview(s: &mut State) {
    let day = 86_400_000;
    let (slack, word) = (
        Source::new("com.tinyspeck.slackmacgap", "Slack"),
        Source::new("com.microsoft.Word", "Microsoft Word"),
    );
    for (ago, action, name, app, text, placed) in [
        (
            6 * day,
            "translate",
            "Translate",
            Some(&word),
            "Merci pour votre retour. Je vous envoie la version finale demain matin.",
            true,
        ),
        (
            day,
            "friendly",
            "Friendly",
            None,
            "Hey! Thanks so much for sorting this out. Lunch is on me next week.",
            true,
        ),
        (
            4000,
            "shorten",
            "Shorten",
            Some(&word),
            "Three things we agreed:\n• Ship the new header on Friday\n• Priya writes the release notes\n• We look at the numbers again in January",
            false,
        ),
        (
            2000,
            "rephrase",
            "Rephrase",
            Some(&slack),
            "Thanks for sending the designs. I went through all of them this morning and they mostly look great. The header still feels a little off to me, though, and I'd like to compare it with the version from last week before we decide. Could we talk tomorrow?",
            true,
        ),
    ] {
        s.history.kept.add(&Written {
            at: now() - ago,
            action,
            name,
            app,
            edit: &text.into(),
            placed,
        });
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
