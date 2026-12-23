//! History: the results WheelAI wrote, kept on this computer so they can be copied later. Results
//! only: the text they replaced, the prompt and the window are never here. Nothing in it can be
//! printed with `{:?}`, so a result can't end up in a log.
use crate::files::{FILE_MAX, ReadError, read_capped, write_atomic};
use crate::{Source, Unread};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Raised by every change to the file's format, which only grows.
pub const HISTORY_VERSION: u8 = 1;
/// The most results kept.
pub const HISTORY_MAX: usize = 200;
/// How many days results can be kept for.
pub const HISTORY_DAYS: [u64; 3] = [1, 7, 30];
/// Formatting bigger than this, as Word can write, is left out: the words are kept without it.
const HTML_MAX: usize = 65_536;
/// Room in the file for everything but the results.
const SPARE: u64 = 1024;
const DAY_MS: i64 = 86_400_000;

/// A result.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    /// When it was written, in milliseconds since 1970.
    pub at: i64,
    /// The action's id, and its name then, as an action of your own may be gone later.
    pub action: String,
    pub name: String,
    /// The app it was for. Empty when apps aren't counted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app_name: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// Whether it went into the app, rather than being offered to copy.
    pub placed: bool,
}
/// A result to keep.
pub struct Written<'a> {
    pub at: i64,
    pub action: &'a str,
    pub name: &'a str,
    pub app: Option<&'a Source>,
    pub edit: &'a crate::Edit,
    pub placed: bool,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    version: u8,
    /// The id the next result gets.
    next: u64,
    /// Newest first.
    items: Vec<Item>,
}
impl Default for History {
    fn default() -> Self {
        Self {
            version: HISTORY_VERSION,
            next: 1,
            items: vec![],
        }
    }
}
/// How much of the file an item takes.
fn size(item: &Item) -> u64 {
    serde_json::to_vec(item).map_or(FILE_MAX, |v| v.len() as u64 + 1)
}
impl History {
    /// Newest first.
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    /// Keeps a result, and lets the oldest go when there are too many or they take too much room.
    /// Returns its id.
    pub fn add(&mut self, kept: &Written) -> u64 {
        let id = self.next;
        self.next += 1;
        let html = kept.edit.html.as_ref().filter(|h| h.len() <= HTML_MAX);
        let item = Item {
            id,
            at: kept.at,
            action: kept.action.into(),
            name: kept.name.into(),
            app: kept.app.map(|a| a.id.clone()).unwrap_or_default(),
            app_name: kept.app.map(|a| a.name.clone()).unwrap_or_default(),
            text: kept.edit.text.clone(),
            html: html.cloned(),
            placed: kept.placed,
        };
        self.items.insert(0, item);
        self.items.truncate(HISTORY_MAX);
        let mut room = FILE_MAX - SPARE;
        let fits = self.items.iter().take_while(|i| {
            let left = room.checked_sub(size(i));
            room = left.unwrap_or(0);
            left.is_some()
        });
        let fits = fits.count();
        self.items.truncate(fits);
        id
    }
    /// How many results are older than `days` at `now`.
    pub fn older(&self, now: i64, days: u64) -> usize {
        self.items.iter().filter(|i| old(i, now, days)).count()
    }
    /// Lets go of results older than `days`. Whether any were.
    pub fn expire(&mut self, now: i64, days: u64) -> bool {
        self.keep(|i| !old(i, now, days)) > 0
    }
    /// Removes a result. Whether it was there.
    pub fn remove(&mut self, id: u64) -> bool {
        self.keep(|i| i.id != id) > 0
    }
    /// Keeps only the results `f` holds for, and returns how many went.
    pub fn keep(&mut self, f: impl Fn(&Item) -> bool) -> usize {
        let before = self.items.len();
        self.items.retain(f);
        before - self.items.len()
    }
    /// Reads the file, or starts afresh when there's none. One that can't be used is left as it is.
    pub fn load(path: &Path) -> Result<Self, Unread> {
        let data = match read_capped(path) {
            Ok(Some(d)) => d,
            Ok(None) => return Ok(Self::default()),
            Err(ReadError::Unsafe | ReadError::Unreadable) => return Err(Unread::Damaged),
        };
        // The version first, so a newer file is told apart from a damaged one.
        #[derive(Deserialize)]
        struct Probe {
            version: u8,
        }
        match serde_json::from_slice::<Probe>(&data) {
            Ok(p) if p.version > HISTORY_VERSION => return Err(Unread::Newer),
            Ok(_) => {}
            Err(_) => return Err(Unread::Damaged),
        }
        let mut history: Self = serde_json::from_slice(&data).map_err(|_| Unread::Damaged)?;
        let last = history.items.iter().map(|i| i.id).max().unwrap_or(0);
        history.next = history.next.max(last.saturating_add(1));
        Ok(history)
    }
    pub fn save(&self, path: &Path) -> Result<(), &'static str> {
        let data = serde_json::to_vec(self).map_err(|_| "Couldn't save history")?;
        write_atomic(path, &data).map_err(|_| "Couldn't save history")
    }
}
fn old(item: &Item, now: i64, days: u64) -> bool {
    now.saturating_sub(item.at) >= days as i64 * DAY_MS
}
