mod days;
mod files;
mod kinds;
mod languages;
mod prompts;
mod settings;
mod transaction;
mod usage;
pub use days::{date_key, day_key, day_number, month_of, weekday};
pub use files::{FILE_MAX, ReadError, WriteError, read_capped, write_atomic};
pub use kinds::{Kind, kind_of};
pub use languages::*;
pub use prompts::*;
pub use settings::*;
pub use transaction::*;
pub use usage::*;

pub const ACTIONS: [(&str, &str, &str); 15] = [
    ("wheel", "Open action wheel", ""),
    ("pause", "Pause or resume", ""),
    (
        "rephrase",
        "Rephrase",
        "Improve clarity and natural wording.",
    ),
    (
        "shorten",
        "Shorten",
        "Be concise without losing information.",
    ),
    (
        "grammar",
        "Fix grammar",
        "Correct grammar and spelling with minimal changes.",
    ),
    (
        "professional",
        "Professional",
        "Use clear and respectful workplace language.",
    ),
    ("friendly", "Friendly", "Make this warm and conversational."),
    (
        "expand",
        "Expand",
        "Clarify without adding facts or commitments.",
    ),
    ("translate", "Translate", "Translate into {language}"),
    ("custom", "Custom", ""),
    ("summary", "Summarize", "Summarize the main points."),
    (
        "bullets",
        "Bullet points",
        "Organize into concise bullet points.",
    ),
    ("simple", "Simplify", "Explain in plain language."),
    (
        "prompt",
        "Improve prompt",
        "Clarify this prompt without executing it.",
    ),
    ("assertive", "Assertive", "Make this direct and respectful."),
];

pub fn validate_text(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err("Select some text first");
    }
    if text.chars().count() > 10_000 {
        return Err("Select at most 10,000 characters");
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
    {
        return Err("Unsupported control characters");
    }
    Ok(())
}

/// Texting shorthand whose digit stands for a sound, not a value: "b4" may become "before".
const SHORTHAND: &[&str] = &[
    "b4", "2day", "2nite", "2morrow", "2moro", "gr8", "l8r", "l8", "w8", "m8", "str8", "4u", "2u",
    "4ever", "any1", "some1", "no1", "every1", "ne1", "sum1", "h8", "2gether", "f2f",
];
/// Tokens a rewrite must not invent or lose: links, emails, mentions, numbers, placeholders, ids.
fn protected(input: &str) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    for word in input
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| ".,!?;:()[]\"'’“”".contains(c)))
    {
        if word.contains("://") || word.contains('@') || word.contains('{') || word.contains('_') {
            found.insert(word.to_string());
            continue;
        }
        if SHORTHAND.contains(&word.to_lowercase().as_str()) {
            continue;
        }
        // Only the numbers in other words matter: "5pm" and "5 PM" both keep 5.
        let chars: Vec<char> = word.chars().collect();
        let mut run = String::new();
        for (i, c) in chars.iter().enumerate() {
            let joins = ".,:/-".contains(*c)
                && !run.is_empty()
                && chars.get(i + 1).is_some_and(|n| n.is_numeric());
            if c.is_numeric() || joins {
                run.push(*c)
            } else if !run.is_empty() {
                found.insert(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            found.insert(run);
        }
    }
    found
}
/// Rejects commentary, invented details and, unless `condense`, lost details.
pub fn validate_output(source: &str, result: &str, condense: bool) -> Result<(), &'static str> {
    validate_text(result).map_err(|_| "Invalid or oversized response")?;
    if result.trim() == source.trim() {
        return Err("Already looks good. Nothing to change.");
    }
    if result.contains("```")
        || [
            "here is",
            "here’s",
            "here's",
            "sure,",
            "assistant:",
            "rephrased:",
        ]
        .iter()
        .any(|prefix| result.trim_start().to_lowercase().starts_with(prefix))
    {
        return Err("Unexpected commentary");
    }
    let (before, after) = (protected(source), protected(result));
    if !after.is_subset(&before) || !condense && !before.is_subset(&after) {
        return Err("Important details changed. Original kept.");
    }
    Ok(())
}
