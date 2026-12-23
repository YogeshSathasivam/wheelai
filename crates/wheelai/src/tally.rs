//! Counting usage as actions run, for the Insights page, and keeping `usage.json` beside the
//! preferences: read at launch, saved at most every 15 seconds and when WheelAI quits.
//!
//! Only ids and numbers are recorded. Words are counted where the text already is and only the
//! counts are kept; the text, the answer and any typed instruction never reach the file.
use super::*;
use std::time::SystemTime;
use wheelai_core::{Attempt, Kept, Outcome, Run, Source, Start, Stats, Unread, kind_of};

/// How often counts are written while WheelAI runs.
const SAVE_EVERY: Duration = Duration::from_secs(15);

pub struct Tally {
    pub stats: Stats,
    /// Where the counts are kept; `None` in previews and when there's no settings folder.
    path: Option<PathBuf>,
    /// Why the file couldn't be used: then nothing is counted or written.
    pub unread: Option<Unread>,
    dirty: bool,
    saved: Instant,
    /// How the next action was started, and when choosing began.
    origin: Start,
    began: Option<Instant>,
    /// The run under way, until it ends.
    going: Option<Going>,
    /// The last result written in place, so Undo can take it back out.
    last: Option<(String, Option<Kept>)>,
}
/// A run under way, as numbers and ids.
struct Going {
    action: String,
    start: Start,
    language: String,
    pick_ms: u64,
    began: Instant,
    words_in: u32,
    /// Words in a result offered to copy, counted once it's copied.
    words_out: u32,
    /// The app the selection is in; Try it has none.
    app: Option<Source>,
}
/// Today's local date as usage keys it.
pub fn today() -> String {
    let ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let t = rune::LocalTime::at(ms);
    wheelai_core::date_key(t.year, t.month, t.day).unwrap_or_else(|| "1970-01-01".into())
}
fn words(s: &str) -> u32 {
    s.split_whitespace().count().min(u32::MAX as usize) as u32
}
fn ms(d: Duration) -> u64 {
    d.as_millis().min(u64::MAX as u128) as u64
}
impl Tally {
    /// Reads the counts kept in `folder`; a preview reads nothing and never writes.
    pub fn load(folder: Option<PathBuf>) -> Self {
        // Previews and tests never read or write the real counts.
        let path = folder
            .filter(|_| !snapshot() && !cfg!(test))
            .map(|f| f.join("usage.json"));
        let today = today();
        let (stats, unread) = match path.as_deref().map(|p| Stats::load(p, &today)) {
            Some(Ok(s)) => (s, None),
            Some(Err(e)) => (Stats::new(&today), Some(e)),
            None => (Stats::new(&today), None),
        };
        Self {
            stats,
            path,
            unread,
            dirty: false,
            saved: Instant::now(),
            origin: Start::Wheel,
            began: None,
            going: None,
            last: None,
        }
    }
    /// Writes the counts when they changed: at most every 15 seconds, or now when `now`. A failed
    /// write keeps them and tries again later; it never interrupts anything.
    pub fn save(&mut self, now: bool) {
        if !self.dirty || self.unread.is_some() || !now && self.saved.elapsed() < SAVE_EVERY {
            return;
        }
        self.saved = Instant::now();
        match &self.path {
            Some(p) if self.stats.save(p).is_err() => {}
            _ => self.dirty = false,
        }
    }
}
impl State {
    fn counting(&self) -> bool {
        self.settings.keep_usage && self.tally.unread.is_none()
    }
    /// A shortcut or the floating button fired: choosing starts now. The Try it field counts as
    /// practice whichever way it started.
    pub fn count_began(&mut self, id: &str, from: Start) {
        self.tally.origin = match from {
            _ if self.local.is_some() => Start::TryIt,
            Start::Shortcut if id == "wheel" => Start::Wheel,
            f => f,
        };
        self.tally.began = Some(Instant::now());
        self.tally.last = None
    }
    /// The action starts: choosing is over.
    pub fn count_start(&mut self, text: &str) {
        let (action, language) = self.doing.clone();
        let began = self.tally.began.unwrap_or_else(Instant::now);
        self.tally.going = Some(Going {
            action,
            start: self.tally.origin,
            language,
            pick_ms: ms(began.elapsed()),
            began,
            words_in: words(text),
            words_out: 0,
            app: self
                .pending
                .as_ref()
                .filter(|_| self.local.is_none())
                .and_then(|t| t.source())
                .cloned(),
        })
    }
    /// The run under way ended; `answer` is the result written or offered, if any.
    pub fn count_end(&mut self, outcome: Outcome, answer: Option<&str>) {
        let Some(g) = self.tally.going.take() else {
            return;
        };
        if !self.counting() {
            return;
        }
        let kind = g.app.as_ref().map(|a| kind_of(&a.id));
        let app = g.app.as_ref().filter(|_| self.settings.count_apps);
        let run = Run {
            action: &g.action,
            outcome,
            start: g.start,
            words_in: g.words_in,
            words_out: answer.map_or(g.words_out, words),
            pick_ms: g.pick_ms,
            done_ms: ms(g.began.elapsed()),
            language: &g.language,
            app,
            kind,
        };
        let kept = self.tally.stats.record(&today(), &run);
        if outcome == Outcome::Replaced {
            self.tally.last = Some((g.action, kept))
        }
        self.tally.dirty = true
    }
    /// A result was offered to copy, because the field couldn't be written: it counts once it's
    /// copied.
    pub fn count_offered(&mut self, answer: &str) {
        if let Some(g) = &mut self.tally.going {
            g.words_out = words(answer)
        }
    }
    /// Why every AI failed, as an outcome.
    pub fn count_failed(&mut self, e: &str) {
        let outcome = if e == "Cancelled" {
            Outcome::Cancelled
        } else if ai::handover(e) || e == "Choose a model" {
            Outcome::Failed
        } else if e.starts_with("Already looks good") {
            Outcome::NoChange
        } else {
            Outcome::Refused
        };
        self.count_end(outcome, None)
    }
    /// Removes the apps already counted, keeping everything else.
    pub fn forget_apps(&mut self) {
        self.tally.stats.forget_apps();
        self.tally.dirty = true
    }
    /// Each AI's part in a run: answered and how long it took, couldn't, or was turned down. A
    /// cancelled try counts for no AI.
    pub fn count_ais(&mut self, tries: &[(ai::Kind, Result<(), &'static str>, u64)]) {
        if !self.counting() {
            return;
        }
        let day = today();
        let first = self.preferred();
        for &(kind, result, ms) in tries {
            let attempt = match result {
                Err("Cancelled") => continue,
                Ok(()) => Attempt::Answered {
                    ms,
                    stood_in: first != Some(kind),
                },
                Err(e) if e.starts_with("Already looks good") => Attempt::Answered {
                    ms,
                    stood_in: first != Some(kind),
                },
                Err(e) if ai::handover(e) => Attempt::Unavailable,
                Err(_) => Attempt::Refused,
            };
            self.tally.stats.ai(&day, kind.id(), attempt);
            self.tally.dirty = true
        }
    }
    /// Undo put the original back: the result no longer counts as kept.
    pub fn count_undone(&mut self) {
        let Some((action, kept)) = self.tally.last.take() else {
            return;
        };
        if self.counting() {
            self.tally.stats.undone(&today(), &action, kept.as_ref());
            self.tally.dirty = true
        }
    }
    /// Empties the counts, starting again today.
    pub fn clear_usage(&mut self) -> Result<(), &'static str> {
        self.tally.stats = Stats::new(&today());
        self.tally.last = None;
        self.tally.dirty = true;
        self.tally.save(true);
        if self.tally.dirty {
            return Err("Couldn't clear insights. Try again.");
        }
        Ok(())
    }
    /// Sets the damaged file aside as `usage.json.bad`, replacing an older one, and starts again.
    pub fn start_usage_over(&mut self) {
        if self.tally.unread != Some(Unread::Damaged) {
            return;
        }
        if let Some(p) = &self.tally.path {
            let bad = p.with_extension("json.bad");
            // Windows won't rename over a file, so the older copy goes first.
            let _ = std::fs::remove_file(&bad);
            if std::fs::rename(p, &bad).is_err() {
                self.status = "Couldn't set the old insights aside.".into();
                return;
            }
        }
        self.tally.unread = None;
        if let Err(e) = self.clear_usage() {
            self.status = e.into()
        }
    }
    /// Saves counts that are due; called every tick.
    pub fn save_usage(&mut self, now: bool) {
        self.tally.save(now)
    }
}
