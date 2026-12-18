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

fn protected(input: &str) -> Vec<String> {
    let mut values = vec![];
    for token in input.split_whitespace() {
        let word = token.trim_matches(&['.', ',', '!', '?', ';', ':', '(', ')', '"'][..]);
        if word.contains("://")
            || word.contains('@')
            || word.contains('{')
            || word.contains('_')
            || word.chars().any(char::is_numeric)
        {
            values.push(word.to_string());
        }
    }
    values.sort();
    values
}
pub fn validate_output(source: &str, result: &str) -> Result<(), &'static str> {
    validate_text(result).map_err(|_| "Invalid or oversized response")?;
    if result == source {
        return Err("No changes needed");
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
    if protected(source) != protected(result) {
        return Err("Important details changed");
    }
    Ok(())
}
