mod days;
mod files;
mod handover;
mod history;
mod kinds;
mod languages;
mod prompts;
mod rich;
mod same;
mod settings;
mod transaction;
mod usage;
pub use days::{
    DAYS, date_key, day_key, day_name, day_number, month_name, month_of, month_short, weekday,
};
pub use files::{FILE_MAX, ReadError, Unread, WriteError, read_capped, write_atomic};
pub use handover::Handover;
pub use history::{HISTORY_DAYS, HISTORY_MAX, HISTORY_VERSION, History, Item, Written};
pub use kinds::{Kind, kind_of};
pub use languages::*;
pub use prompts::*;
pub use rich::{Edit, Rich};
pub use same::{alike, landed, returned, same, untailed};
pub use settings::*;
pub use transaction::*;
pub use usage::*;

/// Every action: its id and name. The first two aren't rewrites: they open the wheel and pause
/// WheelAI. The built-in rewrites' prompts are in [`DEFAULTS`].
pub const ACTIONS: [(&str, &str); 9] = [
    ("wheel", "Open action wheel"),
    ("pause", "Pause or resume"),
    ("rephrase", "Rephrase"),
    ("shorten", "Shorten"),
    ("grammar", "Fix grammar"),
    ("professional", "Professional"),
    ("friendly", "Friendly"),
    ("expand", "Expand"),
    ("translate", "Translate"),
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
/// The ends of a range such as "24-26", which may also be written "24 to 26". They must rise, so
/// that "4-3", which could be a date or a score, stays one token.
fn range(run: &str) -> Option<[&str; 2]> {
    let (from, to) = run.split_once('-')?;
    let number = |s: &str| s.parse::<u32>().ok();
    (number(from)? < number(to)?).then_some([from, to])
}
/// Tokens a rewrite must not invent or lose: links, emails, mentions, numbers, placeholders, ids.
fn protected(input: &str) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    let mut keep = |run: String| match range(&run) {
        Some(ends) => found.extend(ends.map(String::from)),
        None => {
            found.insert(run);
        }
    };
    for word in input
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| ".,!?;:()[]\"'’“”".contains(c)))
    {
        if word.contains("://") || word.contains('@') || word.contains('{') || word.contains('_') {
            keep(word.to_string());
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
                keep(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            keep(run);
        }
    }
    found
}
/// Whether text opens as an AI's own remark does. "Here's" may also open a message, so it counts
/// only when that line introduces something, as in "Here's the text:".
fn commentary(text: &str) -> bool {
    let text = text.trim_start().to_lowercase();
    let line = text.lines().next().unwrap_or_default();
    let starts = |any: &[&str]| any.iter().any(|p| line.starts_with(p));
    starts(&["sure,", "assistant:", "rephrased:"])
        || starts(&["here is", "here’s", "here's"]) && line.contains(':')
}
/// Said of an answer that is the text as it stood.
pub const UNCHANGED: &str = "Already looks good. Nothing to change.";
/// Rejects commentary, invented details and, unless `condense`, lost details.
pub fn validate_output(source: &str, result: &str, condense: bool) -> Result<(), &'static str> {
    validate_text(result).map_err(|_| "Invalid or oversized response")?;
    if result.trim() == source.trim() {
        return Err(UNCHANGED);
    }
    if result.contains("```") || commentary(result) && !commentary(source) {
        return Err("Unexpected commentary");
    }
    // A list's own numbers aren't details: items may merge, split or be numbered by the app.
    let bare = |s: &str| s.lines().map(same::unlisted).collect::<Vec<_>>().join("\n");
    let invented = !protected(&bare(result)).is_subset(&protected(source));
    if invented || !condense && !protected(&bare(source)).is_subset(&protected(result)) {
        return Err("Important details changed. Original kept.");
    }
    Ok(())
}
