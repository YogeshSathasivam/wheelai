use super::files::{ReadError, WriteError, read_capped, write_atomic};
use super::{
    ACTIONS, HISTORY_DAYS, LANGUAGE, OLD_WAY_S, check_prompt, default_prompt, tidy_prompt,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};
type Check<T> = Result<T, &'static str>;
/// The most actions the wheel holds. Add and Search always follow them, so it shows at most
/// nine places.
pub const WHEEL_MAX: usize = 7;
/// Built-in actions WheelAI used to have. Settings that name one are read without it.
const REMOVED: [&str; 6] = [
    "custom",
    "summary",
    "bullets",
    "simple",
    "prompt",
    "assertive",
];

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub action: String,
    pub key: String,
    pub enabled: bool,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub id: String,
    pub name: String,
    pub instruction: String,
    pub enabled: bool,
    /// One of [`ICONS`], or empty for the default. Left out of the file while empty, so
    /// preferences from before icons existed read and write unchanged.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
}
/// The icons a saved action can have, by their Phosphor names.
pub const ICONS: [&str; 14] = [
    "sparkle",
    "magic-wand",
    "heart",
    "star",
    "lightning",
    "rocket-launch",
    "coffee",
    "code",
    "envelope-simple",
    "book-open",
    "graduation-cap",
    "music-notes",
    "leaf",
    "hand-waving",
];
/// Where Orbit's bubble can show: the middle of the screen's bottom or top.
pub const SIDES: [&str; 2] = ["Bottom", "Top"];
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub version: u8,
    pub onboarding_done: bool,
    pub bindings: Vec<Binding>,
    pub tap_ms: u64,
    pub floating: bool,
    pub delay_ms: u64,
    pub undo_seconds: u64,
    pub language: String,
    pub excluded: Vec<String>,
    pub saved: Vec<Saved>,
    /// Prompts rewritten for built-in actions, by action id; only those that differ from the
    /// default. Left out of the file while empty, so files from before it load and are written
    /// unchanged. An id this build doesn't offer is kept but never used.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prompts: BTreeMap<String, String>,
    pub wheel: Vec<String>,
    pub list: bool,
    pub appearance: String,
    pub diagnostics: bool,
    /// Whether WheelAI opens at login. The system decides; this follows what it reports, except
    /// until the first run is over, when it's what to ask the system for then.
    pub login: bool,
    /// How much Orbit moves: `Lively`, `Calm` or `Minimal`. Left out of the file while Lively,
    /// so files from before it load, and are written, unchanged.
    #[serde(default = "lively", skip_serializing_if = "is_lively")]
    pub personality: String,
    /// Which side of the screen Orbit's bubble shows at: one of [`SIDES`]. Left out of the file
    /// while it's the bottom, so files from before it load, and are written, unchanged.
    #[serde(default = "bottom", skip_serializing_if = "is_bottom")]
    pub bubble: String,
    /// The AIs that run actions, in order: the first runs them and the others are backups,
    /// used only when the ones above can't answer. Empty until one is found or added.
    #[serde(default)]
    pub ais: Vec<Ai>,
    /// Whether to look for the AIs this computer already has, once, for someone new. Left out of
    /// the file when it's done, so files from before it never start it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub find_ais: bool,
    /// Try the free AIs in the list before the ones that charge per use. Left out of the file
    /// while on. It was off, and left out while off, before December 2026, so those files turn
    /// it on, once: switching it off is written down and stays.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub free_first: bool,
    /// Files saved while WheelAI could ask Codex for faster answers may name this. It's read so
    /// they still open, then forgotten.
    #[serde(default, skip_serializing)]
    fast_codex: Option<bool>,
    /// Files from before the ordered list name one AI, a model for each of the two, and
    /// whether the other is a backup. They're read into `ais` on load and not written again.
    #[serde(default, skip_serializing)]
    provider: Option<String>,
    #[serde(default, skip_serializing)]
    codex_model: Option<String>,
    #[serde(default, skip_serializing)]
    copilot_model: Option<String>,
    #[serde(default, skip_serializing)]
    fallback: Option<bool>,
    /// The last few languages translated into, most recent first.
    #[serde(default)]
    pub recent_languages: Vec<String>,
    /// Install new releases from GitHub automatically.
    #[serde(default = "yes")]
    pub auto_update: bool,
    /// Count actions and AIs on this computer for the Insights page. Left out of the file while
    /// on, so files from before it load, and are written, unchanged.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub keep_usage: bool,
    /// Whether usage also notes which apps results went to; kinds of text are kept either way.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub count_apps: bool,
    /// How long the old way took, copying text to an AI chat and back, in seconds: what time
    /// saved is worked out from. Left out of the file while it's the default.
    #[serde(default = "old_way", skip_serializing_if = "is_old_way")]
    pub old_way_s: u64,
    /// Whether WheelAI shows in the menu bar or system tray. Left out of the file while it does.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub menu_icon: bool,
    /// Keep results on this computer for the History page. Left out of the file while on.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub keep_history: bool,
    /// How many days they're kept: one of [`HISTORY_DAYS`]. Left out of the file while it's 30.
    #[serde(default = "month", skip_serializing_if = "is_month")]
    pub history_days: u64,
    /// Whether Home still has to say that results are kept. Left out of the file until it has.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub history_note: bool,
}
fn yes() -> bool {
    true
}
fn lively() -> String {
    "Lively".into()
}
fn is_lively(p: &String) -> bool {
    p == "Lively"
}
fn bottom() -> String {
    SIDES[0].into()
}
fn is_bottom(side: &String) -> bool {
    side == SIDES[0]
}
fn is_false(b: &bool) -> bool {
    !b
}
fn is_true(b: &bool) -> bool {
    *b
}
fn old_way() -> u64 {
    OLD_WAY_S
}
fn is_old_way(s: &u64) -> bool {
    *s == OLD_WAY_S
}
fn month() -> u64 {
    30
}
fn is_month(days: &u64) -> bool {
    *days == month()
}
/// One AI in the ordered list and the model chosen for it.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Ai {
    /// The AI's id, such as `codex` or `openrouter`. One this build doesn't know is kept but
    /// never used.
    pub id: String,
    /// The model id; empty means the cheapest available.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
}
impl Ai {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            model: String::new(),
        }
    }
}
/// The most AIs the list holds.
pub const MOST_AIS: usize = 32;
/// An AI or action id as the file keeps them: short, lowercase letters, digits and dashes.
fn ai_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
/// A model id as the providers spell them, such as `gpt-6-luna`,
/// `meta-llama/llama-4-scout:free` or an Azure deployment named `Rewriter-Prod`: short, plain
/// letters and digits, and light on punctuation. Empty is allowed.
pub fn model_id(id: &str) -> bool {
    id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '/' | ':'))
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            onboarding_done: false,
            bindings: [("wheel", "ctrl+space"), ("rephrase", "double:right_shift")]
                .into_iter()
                .map(|(a, k)| Binding {
                    action: a.into(),
                    key: k.into(),
                    enabled: true,
                })
                .collect(),
            tap_ms: 350,
            floating: false,
            delay_ms: 350,
            undo_seconds: 8,
            language: String::new(),
            excluded: vec![],
            saved: vec![],
            prompts: BTreeMap::new(),
            wheel: ACTIONS[2..2 + WHEEL_MAX]
                .iter()
                .map(|a| a.0.to_owned())
                .collect(),
            list: false,
            appearance: "System".into(),
            personality: lively(),
            bubble: bottom(),
            diagnostics: false,
            login: true,
            ais: vec![],
            find_ais: true,
            free_first: true,
            fast_codex: None,
            provider: None,
            codex_model: None,
            copilot_model: None,
            fallback: None,
            recent_languages: vec![],
            auto_update: true,
            keep_usage: true,
            count_apps: true,
            old_way_s: OLD_WAY_S,
            menu_icon: true,
            keep_history: true,
            history_days: month(),
            history_note: true,
        }
    }
}
impl Preferences {
    pub fn actions(&self) -> Vec<(String, String)> {
        ACTIONS
            .iter()
            .map(|a| (a.0.into(), a.1.into()))
            .chain(
                self.saved
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| (a.id.clone(), a.name.clone())),
            )
            .collect()
    }
    pub fn name(&self, id: &str) -> String {
        self.actions()
            .into_iter()
            .find(|a| a.0 == id)
            .map(|a| a.1)
            .unwrap_or_default()
    }
    pub fn instruction(&self, id: &str, input: &str) -> Check<String> {
        let value = match id {
            "wheel" | "pause" => return Err("Choose a transformation"),
            "translate" => {
                let lang = if input.trim().is_empty() {
                    self.language.as_str()
                } else {
                    input.trim()
                };
                if !language(lang) {
                    return Err("Choose a language");
                }
                self.prompt("translate")
                    .unwrap_or_default()
                    .replace(LANGUAGE, lang)
            }
            _ => self
                .prompt(id)
                .map(str::to_owned)
                .or_else(|| {
                    self.saved
                        .iter()
                        .find(|a| a.id == id && a.enabled)
                        .map(|a| a.instruction.clone())
                })
                .ok_or("Action unavailable")?,
        };
        if value.trim().is_empty() || value.len() > 4096 {
            return Err("Enter a shorter, nonempty instruction");
        }
        Ok(value)
    }
    /// The prompt a built-in action runs with: the person's own when they rewrote it. `None` for
    /// actions whose prompt can't be rewritten.
    pub fn prompt(&self, id: &str) -> Option<&str> {
        let default = default_prompt(id)?;
        Some(self.prompts.get(id).map_or(default, String::as_str))
    }
    /// Whether the person rewrote this built-in action's prompt.
    pub fn edited(&self, id: &str) -> bool {
        default_prompt(id).is_some() && self.prompts.contains_key(id)
    }
    /// Keeps `text` as the prompt for built-in action `id`, or forgets it when it's the default.
    pub fn set_prompt(&mut self, id: &str, text: &str) -> Check<()> {
        let default = default_prompt(id).ok_or("Action unavailable")?;
        let text = tidy_prompt(text);
        check_prompt(id, &text)?;
        if text == default {
            self.prompts.remove(id);
        } else {
            self.prompts.insert(id.into(), text);
        }
        Ok(())
    }
    /// Takes an action off the wheel and its shortcuts away, when it's deleted or switched off.
    /// The rest of the wheel closes up; Rephrase comes back only if it was the last action, so
    /// the wheel always holds one.
    pub fn unpin(&mut self, id: &str) {
        self.wheel.retain(|key| key != id);
        if self.wheel.is_empty() {
            self.wheel.push(ACTIONS[2].0.into())
        }
        self.bindings.retain(|b| b.action != id);
    }
    /// Puts action `id` at the end of the wheel, when it has room.
    pub fn add_to_wheel(&mut self, id: &str) -> Check<()> {
        if self.wheel.iter().any(|k| k == id) {
            return Err("Already on the wheel");
        }
        if self.wheel.len() >= WHEEL_MAX {
            return Err("The wheel is full. Remove an action to make room.");
        }
        if !self.wheelable(id) {
            return Err("Action unavailable");
        }
        self.wheel.push(id.into());
        Ok(())
    }
    /// Takes action `id` off the wheel, unless it's the last one there.
    pub fn remove_from_wheel(&mut self, id: &str) -> Check<()> {
        let i = self
            .wheel
            .iter()
            .position(|k| k == id)
            .ok_or("Not on the wheel")?;
        if self.wheel.len() == 1 {
            return Err("The wheel needs at least one action");
        }
        self.wheel.remove(i);
        Ok(())
    }
    /// Moves action `id` to place `to` on the wheel, counted from 0 and kept in range.
    pub fn move_on_wheel(&mut self, id: &str, to: usize) {
        if let Some(i) = self.wheel.iter().position(|k| k == id) {
            let a = self.wheel.remove(i);
            let to = to.min(self.wheel.len());
            self.wheel.insert(to, a)
        }
    }
    /// Whether `id` is an action the wheel can hold: a rewrite this build offers, built in or an
    /// enabled saved action.
    pub fn wheelable(&self, id: &str) -> bool {
        id != "wheel" && id != "pause" && self.actions().iter().any(|a| a.0 == id)
    }
    /// Puts `lang` first among the recent languages.
    pub fn used_language(&mut self, lang: &str) {
        let lang = lang.trim();
        if !language(lang) {
            return;
        }
        self.recent_languages
            .retain(|l| !l.eq_ignore_ascii_case(lang));
        self.recent_languages.insert(0, lang.into());
        self.recent_languages.truncate(4);
    }
    pub fn validate(&self) -> Check<()> {
        if self.version != 1
            || !(200..=600).contains(&self.tap_ms)
            || !(100..=2000).contains(&self.delay_ms)
            || !(3..=30).contains(&self.undo_seconds)
            || !(5..=120).contains(&self.old_way_s)
            || !self.old_way_s.is_multiple_of(5)
            || !matches!(self.appearance.as_str(), "System" | "Dark" | "Light")
            || !matches!(self.personality.as_str(), "Lively" | "Calm" | "Minimal")
            || !HISTORY_DAYS.contains(&self.history_days)
            || !SIDES.contains(&self.bubble.as_str())
            || (!self.language.is_empty() && !language(&self.language))
            || self.recent_languages.len() > 4
            || !self.recent_languages.iter().all(|l| language(l))
        {
            return Err("Unsupported preferences");
        }
        if self.saved.len() > 100
            || self.bindings.len() > 256
            || self.excluded.len() > 256
            || self
                .excluded
                .iter()
                .any(|e| e.is_empty() || e.len() > 256 || e.chars().any(char::is_control))
        {
            return Err("Check preference limits");
        }
        let mut seen = HashSet::new();
        if self.ais.len() > MOST_AIS
            || self
                .ais
                .iter()
                .any(|a| !ai_id(&a.id) || !model_id(&a.model) || !seen.insert(&a.id))
        {
            return Err("Check the AI list");
        }
        let mut ids = HashSet::new();
        for a in &self.saved {
            if !a.id.starts_with("user-")
                || a.id.len() > 64
                || !ids.insert(&a.id)
                || a.name.trim().is_empty()
                || a.name.len() > 80
                || a.name.chars().any(char::is_control)
                || a.instruction.trim().is_empty()
                || a.instruction.len() > 4096
                || !(a.icon.is_empty() || ICONS.contains(&a.icon.as_str()))
            {
                return Err("Check saved action details");
            }
        }
        // Ids are checked for form only, so a file from a build that offers more actions loads.
        if self.prompts.len() > 32
            || self.prompts.iter().any(|(id, text)| {
                !ai_id(id) || tidy_prompt(text) != *text || check_prompt(id, text).is_err()
            })
        {
            return Err("Check edited prompts");
        }
        let available = self.actions();
        let known = |id: &str| available.iter().any(|a| a.0 == id);
        if !(1..=WHEEL_MAX).contains(&self.wheel.len())
            || self.wheel.iter().collect::<HashSet<_>>().len() != self.wheel.len()
            || self.wheel.iter().any(|id| !self.wheelable(id))
        {
            return Err("Choose one to seven distinct actions");
        }
        let mut keys = HashSet::new();
        for b in &self.bindings {
            if !known(&b.action)
                || b.key.is_empty()
                || b.key.len() > 80
                || !b.key.is_ascii()
                || !keys.insert(&b.key)
            {
                return Err("Invalid or duplicate shortcut");
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Check<Self> {
        let data = match read_capped(path) {
            Ok(Some(data)) => data,
            Ok(None) => return Ok(Self::default()),
            Err(ReadError::Unsafe) => return Err("Unsafe preferences file"),
            Err(ReadError::Unreadable) => return Err("Cannot read preferences"),
        };
        let mut value: Self = serde_json::from_slice(&data)
            .map_err(|_| "Invalid preferences. Original file preserved.")?;
        // An empty list is a choice; a missing one is a file from before the list.
        #[derive(Deserialize)]
        struct Listed {
            ais: Option<serde::de::IgnoredAny>,
        }
        let listed: Listed = serde_json::from_slice(&data)
            .map_err(|_| "Invalid preferences. Original file preserved.")?;
        value.upgrade(listed.ais.is_some())?;
        value.upgrade_wheel();
        // Some development builds could also put the bubble at the sides of the screen.
        if matches!(value.bubble.as_str(), "Left" | "Right") {
            value.bubble = bottom()
        }
        value.validate()?;
        Ok(value)
    }
    /// Reads the settings of files from before the ordered AI list into it: the chosen AI
    /// first, then the other when it was the backup. Nothing is lost, and the next save writes
    /// only the list.
    fn upgrade(&mut self, listed: bool) -> Check<()> {
        let provider = self.provider.take();
        self.fast_codex = None;
        let codex = self.codex_model.take().unwrap_or_default();
        let copilot = self.copilot_model.take().unwrap_or_default();
        let fallback = self.fallback.take().unwrap_or(true);
        if listed {
            return Ok(());
        }
        if !model_id(&codex) || !model_id(&copilot) {
            return Err("Unsupported preferences");
        }
        let codex = Ai {
            id: "codex".into(),
            model: codex,
        };
        let copilot = Ai {
            id: "copilot".into(),
            model: copilot,
        };
        self.ais = match provider.as_deref() {
            None | Some("codex") => vec![codex, copilot],
            Some("copilot") => vec![copilot, codex],
            Some(_) => return Err("Unsupported preferences"),
        };
        if !fallback {
            self.ais.truncate(1)
        }
        Ok(())
    }
    /// Reads a wheel from before it held one to seven actions, and settings that name an action
    /// WheelAI no longer has (`REMOVED`). Removed actions come off the wheel, their shortcuts go
    /// and their rewritten prompts are forgotten. Older files have exactly eight on the wheel: if
    /// eight remain, the last one comes off too, staying in the library. A wheel left empty gets
    /// the default. Anything else is left for `validate` to judge.
    fn upgrade_wheel(&mut self) {
        let gone = |id: &str| REMOVED.contains(&id);
        let eight = self.wheel.len() == 8;
        self.wheel.retain(|id| !gone(id));
        if eight {
            self.wheel.truncate(WHEEL_MAX)
        }
        if self.wheel.is_empty() {
            self.wheel = Self::default().wheel
        }
        self.bindings.retain(|b| !gone(&b.action));
        self.prompts.retain(|id, _| !gone(id));
    }
    /// The model chosen for an AI; empty means the cheapest available.
    pub fn model(&self, id: &str) -> &str {
        self.ais
            .iter()
            .find(|a| a.id == id)
            .map_or("", |a| a.model.as_str())
    }
    pub fn save(&self, path: &Path) -> Check<()> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| "Invalid preferences")?;
        write_atomic(path, &data).map_err(|e| match e {
            WriteError::Folder => "Cannot create settings directory",
            WriteError::TooBig => "Preferences exceed size limit",
            WriteError::Write => "Cannot save preferences",
            WriteError::Replace => "Previous settings preserved",
        })
    }
}
/// A language name safe to put in an instruction: letters, spaces and a little punctuation.
pub fn language(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 80
        && s.chars().all(|x| x.is_alphabetic() || " -()".contains(x))
}
