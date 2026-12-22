//! What each action means to the person using it: a line on the wheel, the words while it
//! runs, what changed once it's done, and how Orbit celebrates. Worked out on this Mac from the
//! text before and after, which is never kept or logged.
use crate::mascot::{Cheer, Mood};

/// A line under an action's name on the wheel, so new users learn what it does. An `instruction`
/// (a saved action's, or a built-in's rewritten prompt) says it in the person's own words.
pub fn blurb(id: &str, language: &str, instruction: Option<&str>) -> String {
    if let Some(i) = instruction {
        return first_line(i);
    }
    let words = match id {
        "rephrase" => "Say it more clearly",
        "shorten" => "Cut it down, keep the meaning",
        "grammar" => "Fix spelling and grammar",
        "professional" => "Polished for work",
        "friendly" => "Warm and conversational",
        "expand" => "Add clarity and detail",
        "translate" if !language.is_empty() => return format!("Into {language}"),
        "translate" => "Into another language",
        "custom" => "Describe your own change",
        "summary" => "Just the main points",
        "bullets" => "Turn it into a list",
        "simple" => "Plain, easy words",
        "prompt" => "Sharpen a prompt for AI",
        "assertive" => "Direct and confident",
        _ => "",
    };
    words.into()
}
/// The first line of an instruction, cut to fit the wheel's tag.
pub fn first_line(s: &str) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    match line.char_indices().nth(48) {
        Some((i, _)) => format!("{}…", line[..i].trim_end()),
        None => line.into(),
    }
}

/// The waiting words after `phase` steps of [`busy_phase`], for action `id` called `name`.
pub fn busy_words(id: &str, name: &str, phase: usize) -> String {
    match phase {
        0 => format!("{name}…"),
        1 => match id {
            "shorten" | "summary" => "Trimming it down…",
            "grammar" => "Checking every word…",
            "translate" => "Finding the right words…",
            "friendly" => "Warming it up…",
            "professional" => "Tidying the tone…",
            "expand" => "Filling in the detail…",
            "bullets" => "Sorting the points…",
            "simple" => "Making it plain…",
            _ => "Thinking it over…",
        }
        .into(),
        2 => "Almost there…".into(),
        _ => "Taking a little longer…".into(),
    }
}
/// Which waiting words to show after `seconds` of waiting.
pub fn busy_phase(seconds: f32) -> usize {
    [2.5, 5.5, 9.].iter().filter(|&&t| seconds >= t).count()
}

/// What changed, in a few words: "12 words shorter", "3 fixes", "In Tamil".
pub fn summary(id: &str, language: &str, before: &str, after: &str) -> String {
    let (a, b) = (count(before), count(after));
    let shorter = a.saturating_sub(b);
    let longer = b.saturating_sub(a);
    match id {
        "translate" if !language.is_empty() => format!("In {language}"),
        "translate" => "Translated".into(),
        "grammar" => match changed(before, after) {
            0 => "Replaced".into(),
            1 => "1 fix".into(),
            n => format!("{n} fixes"),
        },
        "bullets" => match after.lines().filter(|l| !l.trim().is_empty()).count() {
            1 => "1 point".into(),
            n => format!("{n} points"),
        },
        _ if shorter >= 2 => format!("{} shorter", words(shorter)),
        _ if longer >= 2 && matches!(id, "expand" | "simple" | "prompt") => {
            format!("{} longer", words(longer))
        }
        "professional" => "More professional".into(),
        "friendly" => "Friendlier".into(),
        "assertive" => "More confident".into(),
        "simple" => "Simpler".into(),
        "rephrase" => "Reworded".into(),
        _ => "Replaced".into(),
    }
}
fn words(n: usize) -> String {
    if n == 1 {
        "1 word".into()
    } else {
        format!("{n} words")
    }
}
fn count(s: &str) -> usize {
    s.split_whitespace().count()
}
/// Words in `after` that aren't in their place from `before`: the size of a word-level edit.
fn changed(before: &str, after: &str) -> usize {
    let a: Vec<_> = before.split_whitespace().collect();
    let b: Vec<_> = after.split_whitespace().collect();
    if a.len() * b.len() > 4_000_000 {
        return a.len().abs_diff(b.len()).max(1);
    }
    // Longest common subsequence, one row at a time.
    let mut row = vec![0usize; b.len() + 1];
    for x in &a {
        let mut diag = 0;
        for (j, y) in b.iter().enumerate() {
            let up = row[j + 1];
            row[j + 1] = if x == y { diag + 1 } else { up.max(row[j]) };
            diag = up;
        }
    }
    b.len() - row[b.len()]
}

/// How Orbit celebrates an action: its own move for the ones it can act out, and one of a few
/// at random for the rest, so it never feels canned.
pub fn cheer(id: &str, seed: u32) -> Cheer {
    match id {
        "shorten" | "summary" | "bullets" => Cheer::Squish,
        "expand" => Cheer::Puff,
        "grammar" => Cheer::Nod,
        "friendly" => Cheer::Hearts,
        "professional" | "assertive" => Cheer::Straighten,
        "translate" => Cheer::Globe,
        _ => [Cheer::Spin, Cheer::Wink, Cheer::Hop][seed as usize % 3],
    }
}
/// A changing number to pick a celebration with.
pub fn seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_micros())
}

/// Orbit's face for one of WheelAI's messages.
pub fn mood(msg: &str) -> Mood {
    match msg {
        "WheelAI paused" => Mood::Sleepy,
        "WheelAI resumed" => Mood::Happy,
        _ if msg.starts_with("Already looks good") => Mood::Happy,
        // Nothing went wrong: there was nothing to work on, or the text moved underneath.
        _ if msg.starts_with("Select")
            || msg.starts_with("Text changed")
            || msg.starts_with("Choose") =>
        {
            Mood::Puzzled
        }
        _ => Mood::Oops,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summaries_say_what_changed() {
        let long = "hey so I wanted to quickly check in about the thing we talked about";
        assert_eq!(
            summary("shorten", "", long, "Checking in on what we discussed"),
            "8 words shorter"
        );
        assert_eq!(
            summary("expand", "", "Thanks", "Thanks so much for this"),
            "4 words longer"
        );
        assert_eq!(summary("translate", "Tamil", "Hi", "வணக்கம்"), "In Tamil");
        assert_eq!(
            summary(
                "grammar",
                "",
                "their going too the store",
                "they're going to the store"
            ),
            "2 fixes"
        );
        assert_eq!(summary("grammar", "", "its fine", "it's fine"), "1 fix");
        assert_eq!(summary("bullets", "", "a, b", "- a\n- b\n"), "2 points");
        assert_eq!(
            summary("friendly", "", "Send it.", "Could you send it?"),
            "Friendlier"
        );
        assert_eq!(summary("custom", "", "a b", "c d"), "Replaced");
        assert_eq!(summary("rephrase", "", "a b c", "a b"), "Reworded");
    }
    #[test]
    fn waiting_words_move_on() {
        assert_eq!(busy_phase(0.), 0);
        assert_eq!(busy_phase(3.), 1);
        assert_eq!(busy_phase(6.), 2);
        assert_eq!(busy_phase(30.), 3);
        assert_eq!(busy_words("shorten", "Shorten", 0), "Shorten…");
        assert_eq!(busy_words("shorten", "Shorten", 1), "Trimming it down…");
        assert_eq!(busy_words("x", "Mine", 3), "Taking a little longer…");
    }
    #[test]
    fn blurbs_for_built_in_and_own_actions() {
        assert_eq!(blurb("translate", "Tamil", None), "Into Tamil");
        assert_eq!(
            blurb("mine", "", Some("Make it rhyme\nplease")),
            "Make it rhyme"
        );
        assert!(blurb("mine", "", Some(&"word ".repeat(30))).ends_with('…'));
        // A rewritten built-in prompt replaces the shipped line.
        assert_eq!(
            blurb("friendly", "", Some("Talk like a pirate")),
            "Talk like a pirate"
        );
        assert_eq!(blurb("friendly", "", None), "Warm and conversational");
    }
    #[test]
    fn faces_match_the_message() {
        assert_eq!(mood("Select some text first"), Mood::Puzzled);
        assert_eq!(mood("Cannot reach the AI"), Mood::Oops);
        assert_eq!(mood("WheelAI paused"), Mood::Sleepy);
    }
}
