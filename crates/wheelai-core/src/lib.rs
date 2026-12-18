mod settings;
mod transaction;
pub use settings::*;
pub use transaction::*;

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
    ("translate", "Translate", "Translate into"),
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

/// Tokens a rewrite must not invent or lose: links, emails, mentions, numbers, placeholders, ids.
fn protected(input: &str) -> std::collections::BTreeSet<String> {
    input
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| ".,!?;:()[]\"'’“”".contains(c)))
        .filter(|w| {
            w.contains("://")
                || w.contains('@')
                || w.contains('{')
                || w.contains('_')
                || w.chars().any(char::is_numeric)
        })
        .map(str::to_string)
        .collect()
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
