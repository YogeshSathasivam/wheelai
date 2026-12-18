use super::ACTIONS;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io::Write, path::Path};
type Check<T> = Result<T, &'static str>;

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
    pub wheel: Vec<String>,
    pub list: bool,
    pub appearance: String,
    pub diagnostics: bool,
    pub login: bool,
    /// How much Orbit moves: `Lively`, `Calm` or `Minimal`. Left out of the file while Lively,
    /// so files from before it load, and are written, unchanged.
    #[serde(default = "lively", skip_serializing_if = "is_lively")]
    pub personality: String,
    /// Which AI runs the actions: `codex` or `copilot`.
    #[serde(default = "codex")]
    pub provider: String,
    /// Model ids chosen per provider; empty means the cheapest available.
    #[serde(default)]
    pub codex_model: String,
    #[serde(default)]
    pub copilot_model: String,
    /// Use the other linked AI when the chosen one is unavailable or out of usage.
    #[serde(default = "yes")]
    pub fallback: bool,
    /// The last few languages translated into, most recent first.
    #[serde(default)]
    pub recent_languages: Vec<String>,
    /// Install new releases from GitHub automatically.
    #[serde(default = "yes")]
    pub auto_update: bool,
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
fn codex() -> String {
    "codex".into()
}
/// A model id as the providers spell them: short, lowercase and punctuation-light.
fn model_id(id: &str) -> bool {
    id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '.' | '_'))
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
            wheel: ACTIONS[2..10].iter().map(|a| a.0.to_owned()).collect(),
            list: false,
            appearance: "System".into(),
            personality: lively(),
            diagnostics: false,
            login: false,
            provider: codex(),
            codex_model: String::new(),
            copilot_model: String::new(),
            fallback: true,
            recent_languages: vec![],
            auto_update: true,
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
            "custom" => input.trim().into(),
            "translate" => {
                let lang = if input.trim().is_empty() {
                    self.language.as_str()
                } else {
                    input.trim()
                };
                if !language(lang) {
                    return Err("Choose a language");
                }
                format!("Translate into {lang}")
            }
            _ => ACTIONS
                .iter()
                .find(|a| a.0 == id)
                .map(|a| a.2.to_owned())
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
    pub fn unpin(&mut self, id: &str) {
        if let Some(i) = self.wheel.iter().position(|key| key == id) {
            self.wheel[i] = ACTIONS[2..]
                .iter()
                .find(|a| !self.wheel.iter().any(|k| k == a.0))
                .unwrap()
                .0
                .into();
        }
        self.bindings.retain(|b| b.action != id);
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
            || !matches!(self.appearance.as_str(), "System" | "Dark" | "Light")
            || !matches!(self.personality.as_str(), "Lively" | "Calm" | "Minimal")
            || (!self.language.is_empty() && !language(&self.language))
            || !matches!(self.provider.as_str(), "codex" | "copilot")
            || !model_id(&self.codex_model)
            || !model_id(&self.copilot_model)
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
        let available = self.actions();
        let known = |id: &str| available.iter().any(|a| a.0 == id);
        if self.wheel.len() != 8
            || self.wheel.iter().collect::<HashSet<_>>().len() != 8
            || self
                .wheel
                .iter()
                .any(|id| !known(id) || id == "wheel" || id == "pause")
        {
            return Err("Choose eight distinct actions");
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
        if !path.try_exists().map_err(|_| "Cannot read preferences")? {
            return Ok(Self::default());
        }
        if path.is_symlink()
            || fs::metadata(path)
                .map_err(|_| "Cannot inspect preferences")?
                .len()
                > 1_048_576
        {
            return Err("Unsafe preferences file");
        }
        let data = fs::read(path).map_err(|_| "Cannot read preferences")?;
        let value: Self = serde_json::from_slice(&data)
            .map_err(|_| "Invalid preferences. Original file preserved.")?;
        value.validate()?;
        Ok(value)
    }
    pub fn save(&self, path: &Path) -> Check<()> {
        self.validate()?;
        let parent = path.parent().ok_or("Invalid settings location")?;
        fs::create_dir_all(parent).map_err(|_| "Cannot create settings directory")?;
        let mut tmp =
            tempfile::NamedTempFile::new_in(parent).map_err(|_| "Cannot prepare preferences")?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| "Invalid preferences")?;
        if data.len() > 1_048_576 {
            return Err("Preferences exceed size limit");
        }
        tmp.write_all(&data)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| "Cannot save preferences")?;
        tmp.persist(path)
            .map_err(|_| "Previous settings preserved")?;
        Ok(())
    }
}
/// A language name safe to put in an instruction: letters, spaces and a little punctuation.
pub fn language(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 80
        && s.chars().all(|x| x.is_alphabetic() || " -()".contains(x))
}
