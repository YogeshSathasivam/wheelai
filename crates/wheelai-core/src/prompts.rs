//! The prompts of the built-in actions, which people may rewrite. Only the action's instruction
//! changes: the AI still gets WheelAI's fixed rules around it, and every answer is still checked
//! the way the action's own answers are.
use super::ACTIONS;

/// Where Translate's prompt puts the language.
pub const LANGUAGE: &str = "{language}";
/// The longest prompt, leaving room for a language within an instruction's 4,096 bytes.
pub const PROMPT_MAX: usize = 4000;
/// The built-in actions whose prompt can be rewritten. Custom has none: it's typed each time.
pub const EDITABLE: [&str; 12] = [
    "rephrase",
    "shorten",
    "grammar",
    "professional",
    "friendly",
    "expand",
    "translate",
    "summary",
    "bullets",
    "simple",
    "prompt",
    "assertive",
];

/// The prompt a built-in action ships with, if it can be rewritten.
pub fn default_prompt(id: &str) -> Option<&'static str> {
    if !EDITABLE.contains(&id) {
        return None;
    }
    ACTIONS.iter().find(|a| a.0 == id).map(|a| a.2)
}

/// Why `text` can't be the prompt for `id`, if it can't. `text` is taken as given: callers trim.
pub fn check_prompt(id: &str, text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err("Write a prompt, or restore the default");
    }
    if text.len() > PROMPT_MAX {
        return Err("Make the prompt shorter");
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("Remove special characters from the prompt");
    }
    if id == "translate" && text.matches(LANGUAGE).count() != 1 {
        return Err("Keep {language} once, where the language goes");
    }
    Ok(())
}

/// A prompt as typed, ready to keep: Windows line ends made plain and the ends trimmed.
pub fn tidy_prompt(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string()
}
