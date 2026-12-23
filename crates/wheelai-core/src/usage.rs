//! Usage counted on this computer: which actions and AIs ran, how they ended, and the time
//! saved, per local day. Only ids, numbers and the day are kept: never the text, the AI's answer,
//! a typed instruction, window titles or the time of day. Recording takes no text argument, so
//! none can slip in.
//!
//! The format only grows: fields are added with defaults and never renamed or removed. Every
//! change to it, even an added field, raises [`STATS_VERSION`], so an older WheelAI that meets a
//! newer file leaves it alone instead of dropping what it doesn't know.
use super::days::{day_key, day_number};
use super::files::{FILE_MAX, ReadError, read_capped, write_atomic};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

/// The format this build reads and writes.
pub const STATS_VERSION: u8 = 1;
/// How many days of daily counts are kept; all-time totals are kept for good.
pub const KEEP_DAYS: i64 = 400;
/// Time spent choosing counts for at most this long per action, so a wheel left open while
/// someone stepped away can't wipe out what the others saved.
pub const PICK_CAP_MS: u64 = 120_000;
/// A copied result still needs pasting, which the old way had too.
pub const PASTE_MS: u64 = 2_000;
/// The old round trip, in seconds, unless the person sets their own.
pub const OLD_WAY_S: u64 = 30;
const MOST_ACTIONS: usize = 128;
const MOST_AIS: usize = 32;
const MOST_LANGUAGES: usize = 32;
const MOST_APPS: usize = 64;
const MOST_KINDS: usize = 16;
const MOST_BY_APP: usize = 16;

fn zero32(n: &u32) -> bool {
    *n == 0
}
fn zero64(n: &u64) -> bool {
    *n == 0
}
fn add(a: &mut u32, b: u32) {
    *a = a.saturating_add(b)
}
fn add64(a: &mut u64, b: u64) {
    *a = a.saturating_add(b)
}

/// Everything counted since `since`.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Stats {
    pub version: u8,
    /// The local day counting started.
    pub since: String,
    /// The last [`KEEP_DAYS`] days with any activity, by `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub days: BTreeMap<String, Day>,
    /// Every day since `since`, so All time outlasts the daily counts.
    #[serde(default)]
    pub total: Day,
}
/// One day's counts, or the sum of several.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Day {
    /// By action id: a built-in's, a saved action's `user-…`, or `custom`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub actions: BTreeMap<String, Act>,
    /// By AI id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ais: BTreeMap<String, AiTally>,
    /// Translate's languages, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub languages: BTreeMap<String, u32>,
    /// The apps results went to, by the id Never use in keeps.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub apps: BTreeMap<String, AppTally>,
    /// Kept results by kind of text, such as `messages`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "Starts::is_empty")]
    pub starts: Starts,
    /// Words in the selections rewritten, and in the results.
    #[serde(skip_serializing_if = "zero64")]
    pub words_in: u64,
    #[serde(skip_serializing_if = "zero64")]
    pub words_out: u64,
}
/// How one action's runs ended.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Act {
    #[serde(skip_serializing_if = "zero32")]
    pub replaced: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub copied: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub no_change: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub refused: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub failed: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub cancelled: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub undone: u32,
    /// Results kept in another app (not undone), and how many of them were copied: with
    /// `pick_ms`, what time saved is worked out from.
    #[serde(skip_serializing_if = "zero32")]
    pub kept: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub kept_copied: u32,
    /// Time spent choosing for the kept results, each capped at [`PICK_CAP_MS`].
    #[serde(skip_serializing_if = "zero64")]
    pub pick_ms: u64,
    /// Shortcut to done for every result, for the average.
    #[serde(skip_serializing_if = "zero64")]
    pub done_ms: u64,
}
/// How one AI did.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct AiTally {
    #[serde(skip_serializing_if = "zero32")]
    pub answered: u32,
    /// Answers given while it wasn't first in the list.
    #[serde(skip_serializing_if = "zero32")]
    pub stood_in: u32,
    /// Signed out, out of uses, busy or unreachable.
    #[serde(skip_serializing_if = "zero32")]
    pub unavailable: u32,
    /// Answers WheelAI turned down.
    #[serde(skip_serializing_if = "zero32")]
    pub refused: u32,
    /// Time spent answering, for the average.
    #[serde(skip_serializing_if = "zero64")]
    pub ms: u64,
}
/// One app's results; the name is the latest seen, so a renamed app shows its new name.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct AppTally {
    pub name: String,
    pub kind: String,
    #[serde(skip_serializing_if = "zero32")]
    pub results: u32,
    /// Results by action id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub by: BTreeMap<String, u32>,
}
/// How actions were started.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Starts {
    #[serde(skip_serializing_if = "zero32")]
    pub wheel: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub shortcut: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub floating: u32,
    #[serde(skip_serializing_if = "zero32")]
    pub try_it: u32,
}
impl Starts {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// How a run ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Written in place of the selection.
    Replaced,
    /// The field couldn't be written, so the result was offered to copy.
    Copied,
    /// "Already looks good."
    NoChange,
    /// Every answer was turned down.
    Refused,
    /// No AI could answer.
    Failed,
    /// Stopped, or the text changed first.
    Cancelled,
}
/// Where a run was started.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Start {
    /// The wheel or list, from its shortcut.
    #[default]
    Wheel,
    /// An action's own shortcut, Quick Rephrase included.
    Shortcut,
    /// The floating button.
    Floating,
    /// Home's Try it field: practice, so it never counts as time saved.
    TryIt,
}
/// One run, as numbers and ids.
#[derive(Clone, Copy, Debug)]
pub struct Run<'a> {
    pub action: &'a str,
    pub outcome: Outcome,
    pub start: Start,
    pub words_in: u32,
    pub words_out: u32,
    /// From the shortcut to the action starting.
    pub pick_ms: u64,
    /// From the shortcut to the result.
    pub done_ms: u64,
    /// Translate's language, or empty.
    pub language: &'a str,
    /// The app the result went to, unless apps aren't counted.
    pub app: Option<&'a crate::Source>,
    /// The kind of text, for a result in another app.
    pub kind: Option<crate::Kind>,
}
/// One AI's part in a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attempt {
    Answered { ms: u64, stood_in: bool },
    Unavailable,
    Refused,
}
/// A kept result, remembered so Undo can take it back out of the day it was counted on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Kept {
    pub day: String,
    pub action: String,
    pub pick_ms: u64,
    pub kind: Option<crate::Kind>,
    pub app: Option<String>,
}
/// Why the usage file wasn't loaded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unread {
    /// Damaged, a link, too big, or not valid: left as it is.
    Damaged,
    /// Written by a newer WheelAI: left as it is, so that one gets it back whole.
    Newer,
}

/// An action or AI id as usage keeps them: lowercase letters, digits and dashes.
fn usage_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
/// An app id: a bundle ID, package family or executable name.
fn app_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 255 && id.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}
/// The entry for `key`, unless the map is full: past a cap, new keys are dropped, never an error.
fn slot<'a, V: Default>(
    map: &'a mut BTreeMap<String, V>,
    key: &str,
    cap: usize,
) -> Option<&'a mut V> {
    if !map.contains_key(key) && map.len() >= cap {
        return None;
    }
    Some(map.entry(key.to_string()).or_default())
}

impl Act {
    /// Every run, however it ended.
    pub fn runs(&self) -> u32 {
        [
            self.replaced,
            self.copied,
            self.no_change,
            self.refused,
            self.failed,
            self.cancelled,
        ]
        .into_iter()
        .fold(0, u32::saturating_add)
    }
    /// Results written or copied.
    pub fn results(&self) -> u32 {
        self.replaced.saturating_add(self.copied)
    }
    /// The old round trip for each kept result, less the time spent choosing and pasting.
    pub fn saved_ms(&self, old_way_s: u64) -> u64 {
        (self.kept as u64 * old_way_s * 1000)
            .saturating_sub(self.pick_ms)
            .saturating_sub(self.kept_copied as u64 * PASTE_MS)
    }
    fn merge(&mut self, o: &Act) {
        add(&mut self.replaced, o.replaced);
        add(&mut self.copied, o.copied);
        add(&mut self.no_change, o.no_change);
        add(&mut self.refused, o.refused);
        add(&mut self.failed, o.failed);
        add(&mut self.cancelled, o.cancelled);
        add(&mut self.undone, o.undone);
        add(&mut self.kept, o.kept);
        add(&mut self.kept_copied, o.kept_copied);
        add64(&mut self.pick_ms, o.pick_ms);
        add64(&mut self.done_ms, o.done_ms);
    }
}
impl AiTally {
    fn merge(&mut self, o: &AiTally) {
        add(&mut self.answered, o.answered);
        add(&mut self.stood_in, o.stood_in);
        add(&mut self.unavailable, o.unavailable);
        add(&mut self.refused, o.refused);
        add64(&mut self.ms, o.ms);
    }
}
impl Day {
    /// Every run of every action.
    pub fn runs(&self) -> u32 {
        self.actions
            .values()
            .map(Act::runs)
            .fold(0, u32::saturating_add)
    }
    /// Results written or copied.
    pub fn results(&self) -> u32 {
        self.actions
            .values()
            .map(Act::results)
            .fold(0, u32::saturating_add)
    }
    /// Actions that ran to an end other than being cancelled: a result, "already looks good",
    /// an answer turned down or no AI able to answer. Each means WheelAI was used that day.
    pub fn used(&self) -> u32 {
        self.actions
            .values()
            .map(|a| a.runs().saturating_sub(a.cancelled))
            .fold(0, u32::saturating_add)
    }
    /// Time saved over the old way, in milliseconds.
    pub fn saved_ms(&self, old_way_s: u64) -> u64 {
        self.actions
            .values()
            .map(|a| a.saved_ms(old_way_s))
            .fold(0, u64::saturating_add)
    }
    /// The average time from shortcut to result, in milliseconds.
    pub fn average_ms(&self) -> Option<u64> {
        let n = self.results() as u64;
        let ms = self
            .actions
            .values()
            .map(|a| a.done_ms)
            .fold(0, u64::saturating_add);
        (n > 0).then(|| ms / n)
    }
    fn merge(&mut self, o: &Day) {
        for (k, v) in &o.actions {
            self.actions.entry(k.clone()).or_default().merge(v)
        }
        for (k, v) in &o.ais {
            self.ais.entry(k.clone()).or_default().merge(v)
        }
        for (k, v) in &o.languages {
            add(self.languages.entry(k.clone()).or_default(), *v)
        }
        for (k, v) in &o.apps {
            let a = self.apps.entry(k.clone()).or_default();
            // Days merge oldest first, so the newest name and kind win.
            a.name.clone_from(&v.name);
            a.kind.clone_from(&v.kind);
            add(&mut a.results, v.results);
            for (id, n) in &v.by {
                add(a.by.entry(id.clone()).or_default(), *n)
            }
        }
        for (k, v) in &o.kinds {
            add(self.kinds.entry(k.clone()).or_default(), *v)
        }
        add(&mut self.starts.wheel, o.starts.wheel);
        add(&mut self.starts.shortcut, o.starts.shortcut);
        add(&mut self.starts.floating, o.starts.floating);
        add(&mut self.starts.try_it, o.starts.try_it);
        add64(&mut self.words_in, o.words_in);
        add64(&mut self.words_out, o.words_out);
    }
    fn check(&self) -> bool {
        self.actions.len() <= MOST_ACTIONS
            && self.actions.keys().all(|k| usage_id(k))
            && self.ais.len() <= MOST_AIS
            && self.ais.keys().all(|k| usage_id(k))
            && self.languages.len() <= MOST_LANGUAGES
            && self.languages.keys().all(|k| super::language(k))
            && self.kinds.len() <= MOST_KINDS
            && self.kinds.keys().all(|k| usage_id(k))
            && self.apps.len() <= MOST_APPS
            && self.apps.iter().all(|(k, a)| {
                app_id(k)
                    && a.name.chars().count() <= 80
                    && !a.name.chars().any(char::is_control)
                    && (a.kind.is_empty() || usage_id(&a.kind))
                    && a.by.len() <= MOST_BY_APP
                    && a.by.keys().all(|k| usage_id(k))
            })
    }
}

impl Stats {
    /// Nothing counted yet, starting `today`.
    pub fn new(today: &str) -> Self {
        Self {
            version: STATS_VERSION,
            since: today.into(),
            days: BTreeMap::new(),
            total: Day::default(),
        }
    }
    /// Reads the file, or starts afresh when there's none. A file that can't be used is left
    /// exactly as it is.
    pub fn load(path: &Path, today: &str) -> Result<Self, Unread> {
        let data = match read_capped(path) {
            Ok(Some(d)) => d,
            Ok(None) => return Ok(Self::new(today)),
            Err(ReadError::Unsafe | ReadError::Unreadable) => return Err(Unread::Damaged),
        };
        // The version first, so a newer file is told apart from a damaged one.
        #[derive(Deserialize)]
        struct Probe {
            version: u8,
        }
        match serde_json::from_slice::<Probe>(&data) {
            Ok(p) if p.version > STATS_VERSION => return Err(Unread::Newer),
            Ok(_) => {}
            Err(_) => return Err(Unread::Damaged),
        }
        let stats: Self = serde_json::from_slice(&data).map_err(|_| Unread::Damaged)?;
        stats.validate().map_err(|_| Unread::Damaged)?;
        Ok(stats)
    }
    /// Writes the counts, making room first when they've outgrown the largest file WheelAI
    /// keeps ([`FILE_MAX`]).
    pub fn save(&mut self, path: &Path) -> Result<(), &'static str> {
        self.validate()?;
        let bytes = |s: &Self| serde_json::to_vec(s).map_err(|_| "Invalid usage");
        let mut data = bytes(self)?;
        if data.len() as u64 > FILE_MAX {
            self.slim(data.len());
            data = bytes(self)?;
        }
        write_atomic(path, &data).map_err(|_| "Couldn't save usage")
    }
    /// Brings counts of `size` bytes well under the limit, so it isn't needed again for weeks.
    /// The oldest days first forget which apps they counted, by far the largest part and only
    /// shown for the last 30 days; if that isn't enough, the oldest days go. All time stays whole.
    fn slim(&mut self, size: usize) {
        let len = |d: &Day| serde_json::to_vec(d).map_or(0, |v| v.len());
        let mut over = size.saturating_sub(FILE_MAX as usize / 8 * 7);
        for d in self.days.values_mut() {
            if over == 0 {
                return;
            }
            let before = len(d);
            d.apps.clear();
            over = over.saturating_sub(before - len(d))
        }
        while over > 0
            && let Some((_, d)) = self.days.pop_first()
        {
            over = over.saturating_sub(len(&d))
        }
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.version != STATS_VERSION
            || day_number(&self.since).is_none()
            || self.days.len() > KEEP_DAYS as usize
            || self.days.keys().any(|k| day_number(k).is_none())
            || !self.days.values().all(Day::check)
            || !self.total.check()
        {
            return Err("Invalid usage");
        }
        Ok(())
    }

    /// Counts a run on `today`; returns what Undo needs when it's a kept result.
    pub fn record(&mut self, today: &str, run: &Run) -> Option<Kept> {
        if !usage_id(run.action) {
            return None;
        }
        let result = matches!(run.outcome, Outcome::Replaced | Outcome::Copied);
        let kept = result && run.start != Start::TryIt;
        let pick = run.pick_ms.min(PICK_CAP_MS);
        let language = (result && super::language(run.language)).then_some(run.language);
        // An app with no usable id, or a name that couldn't be kept, isn't counted by app.
        let app = run.app.filter(|s| {
            app_id(&s.id) && s.name.chars().count() <= 80 && !s.name.chars().any(char::is_control)
        });
        self.each(today, |d| {
            match run.start {
                Start::Wheel => add(&mut d.starts.wheel, 1),
                Start::Shortcut => add(&mut d.starts.shortcut, 1),
                Start::Floating => add(&mut d.starts.floating, 1),
                Start::TryIt => add(&mut d.starts.try_it, 1),
            }
            if result {
                add64(&mut d.words_in, run.words_in as u64);
                add64(&mut d.words_out, run.words_out as u64);
            }
            if let Some(l) = language
                && let Some(n) = slot(&mut d.languages, l, MOST_LANGUAGES)
            {
                add(n, 1)
            }
            let Some(a) = slot(&mut d.actions, run.action, MOST_ACTIONS) else {
                return;
            };
            add(
                match run.outcome {
                    Outcome::Replaced => &mut a.replaced,
                    Outcome::Copied => &mut a.copied,
                    Outcome::NoChange => &mut a.no_change,
                    Outcome::Refused => &mut a.refused,
                    Outcome::Failed => &mut a.failed,
                    Outcome::Cancelled => &mut a.cancelled,
                },
                1,
            );
            if result {
                add64(&mut a.done_ms, run.done_ms)
            }
            if kept {
                add(&mut a.kept, 1);
                add64(&mut a.pick_ms, pick);
                if run.outcome == Outcome::Copied {
                    add(&mut a.kept_copied, 1)
                }
            }
            if !kept {
                return;
            }
            if let Some(k) = run.kind
                && let Some(n) = slot(&mut d.kinds, k.id(), MOST_KINDS)
            {
                add(n, 1)
            }
            if let Some(s) = app
                && let Some(t) = slot(&mut d.apps, &s.id, MOST_APPS)
            {
                t.name.clone_from(&s.name);
                t.kind = run.kind.map_or("", |k| k.id()).into();
                add(&mut t.results, 1);
                if let Some(n) = slot(&mut t.by, run.action, MOST_BY_APP) {
                    add(n, 1)
                }
            }
        });
        (kept && day_number(today).is_some()).then(|| Kept {
            day: today.into(),
            action: run.action.into(),
            pick_ms: pick,
            kind: run.kind,
            app: app.map(|s| s.id.clone()),
        })
    }
    /// Counts one AI's part in a run.
    pub fn ai(&mut self, today: &str, ai: &str, attempt: Attempt) {
        if !usage_id(ai) {
            return;
        }
        self.each(today, |d| {
            let Some(t) = slot(&mut d.ais, ai, MOST_AIS) else {
                return;
            };
            match attempt {
                Attempt::Answered { ms, stood_in } => {
                    add(&mut t.answered, 1);
                    add64(&mut t.ms, ms);
                    if stood_in {
                        add(&mut t.stood_in, 1)
                    }
                }
                Attempt::Unavailable => add(&mut t.unavailable, 1),
                Attempt::Refused => add(&mut t.refused, 1),
            }
        })
    }
    /// Counts an Undo on `today`, and takes the result back out of what it saved on the day it
    /// was counted, even when that was yesterday.
    pub fn undone(&mut self, today: &str, action: &str, kept: Option<&Kept>) {
        if !usage_id(action) {
            return;
        }
        self.each(today, |d| {
            if let Some(a) = slot(&mut d.actions, action, MOST_ACTIONS) {
                add(&mut a.undone, 1)
            }
        });
        let Some(k) = kept else { return };
        let take = |d: &mut Day| {
            if let Some(a) = d.actions.get_mut(&k.action) {
                a.kept = a.kept.saturating_sub(1);
                a.pick_ms = a.pick_ms.saturating_sub(k.pick_ms);
            }
            if let Some(n) = k.kind.and_then(|kind| d.kinds.get_mut(kind.id())) {
                *n = n.saturating_sub(1)
            }
            if let Some(t) = k.app.as_ref().and_then(|id| d.apps.get_mut(id)) {
                t.results = t.results.saturating_sub(1);
                if let Some(n) = t.by.get_mut(&k.action) {
                    *n = n.saturating_sub(1)
                }
            }
        };
        if let Some(d) = self.days.get_mut(&k.day) {
            take(d)
        }
        take(&mut self.total)
    }
    /// Removes every app id and name, keeping the kinds of text.
    pub fn forget_apps(&mut self) {
        self.total.apps.clear();
        for d in self.days.values_mut() {
            d.apps.clear()
        }
    }
    /// Whether any app is kept.
    pub fn has_apps(&self) -> bool {
        !self.total.apps.is_empty() || self.days.values().any(|d| !d.apps.is_empty())
    }
    /// Applies a change to today and to the total, dropping days past [`KEEP_DAYS`].
    fn each(&mut self, today: &str, f: impl Fn(&mut Day)) {
        let Some(n) = day_number(today) else { return };
        f(&mut self.total);
        f(self.days.entry(today.into()).or_default());
        let oldest = day_key(n - KEEP_DAYS + 1);
        self.days.retain(|k, _| *k >= oldest);
        // Clock changes could leave more keys than days in the window.
        while self.days.len() > KEEP_DAYS as usize {
            self.days.pop_first();
        }
    }

    /// The last `days` days up to `today`, or everything when `None`.
    pub fn span(&self, today: &str, days: Option<i64>) -> Day {
        let (Some(n), Some(days)) = (day_number(today), days) else {
            return self.total.clone();
        };
        let first = day_key(n - days + 1);
        let mut sum = Day::default();
        for d in self.days.range(first..=today.to_string()).map(|(_, d)| d) {
            sum.merge(d)
        }
        sum
    }
    /// Actions used ([`Day::used`]) on each of the last `days` days, oldest first.
    pub fn daily(&self, today: &str, days: i64) -> Vec<u32> {
        let Some(n) = day_number(today) else {
            return vec![];
        };
        (n - days + 1..=n)
            .map(|i| self.days.get(&day_key(i)).map_or(0, Day::used))
            .collect()
    }
    /// The run of days WheelAI was used ([`Day::used`]) that ends today or yesterday, and the
    /// longest run kept.
    pub fn streak(&self, today: &str) -> (u32, u32) {
        let Some(today) = day_number(today) else {
            return (0, 0);
        };
        let active: Vec<i64> = self
            .days
            .iter()
            .filter(|(_, d)| d.used() > 0)
            .filter_map(|(k, _)| day_number(k))
            .filter(|n| *n <= today)
            .collect();
        let (mut best, mut run, mut prev) = (0, 0, None::<i64>);
        for &n in &active {
            run = if prev == Some(n - 1) { run + 1 } else { 1 };
            best = best.max(run);
            prev = Some(n);
        }
        let current = match prev {
            Some(p) if p >= today - 1 => run,
            _ => 0,
        };
        (current, best)
    }
}
