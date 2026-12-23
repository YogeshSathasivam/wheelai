//! Whether two pieces of text say the same thing, for reading an edit back. Editors report what
//! they hold in their own way: many leave out blank lines, add a list's numbers or drop them,
//! curl quotes, or turn "..." into "…". None of that is a different text. Missing, extra or
//! reordered words are.

/// Bullets apps draw before a list's items and nobody types. Word's come from the Symbol font.
const DRAWN: &str = "•◦▪▫‣⁃●○■□\u{f0b7}\u{f0a7}\u{f0fc}";
/// Those people type.
const TYPED: &str = "-–*·∙";

/// `line` without the bullet at its start.
fn unbulleted(line: &str) -> &str {
    let start = line.trim_start();
    let mark = start.split(char::is_whitespace).next().unwrap_or_default();
    let mut c = mark.chars();
    match (c.next(), c.next()) {
        (Some(m), None) if DRAWN.contains(m) || TYPED.contains(m) => &start[mark.len()..],
        _ => line,
    }
}
/// `line` without the number or bullet of a list item at its start: `1.`, `2)`, `a.`, `iv.` or
/// `•`, followed by a space, a tab or nothing.
pub fn unlisted(line: &str) -> &str {
    let start = line.trim_start();
    let mark = start.split(char::is_whitespace).next().unwrap_or_default();
    let rest = &start[mark.len()..];
    let count = |s: &str| {
        let digits = s.len() <= 3 && s.chars().all(|c| c.is_ascii_digit());
        let letter = s.len() == 1 && s.chars().all(|c| c.is_ascii_alphabetic());
        let roman = s.len() <= 5 && s.chars().all(|c| "ivx".contains(c));
        !s.is_empty() && (digits || letter || roman)
    };
    let numbered = mark.strip_suffix(['.', ')']).is_some_and(count)
        // macOS text views put a list's number between tabs, with no full stop.
        || line.starts_with('\t') && rest.starts_with('\t') && count(mark);
    if numbered { rest } else { unbulleted(line) }
}

/// `text` without the number of the item after it, which browsers read along with a selection
/// that ends where a list's item does: `one item2. `.
pub fn untailed(text: &str) -> &str {
    let end = text.trim_end();
    if end.len() == text.len() {
        return text;
    }
    let digits = |s: &str| s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    match end.strip_suffix(['.', ')']) {
        Some(rest) if (1..=3).contains(&digits(rest)) => &rest[..rest.len() - digits(rest)],
        _ => text,
    }
}
/// Two ways to read a list's numbers: as the app's, so left out, or as text, for apps that run
/// a selection's items together ("one2. two"), where no line shows which numbers are a list's.
const WAYS: [fn(&str) -> &str; 2] = [unlisted, unbulleted];

/// The text's letters and signs alone: no spacing, bullets or invisible characters, and one kind
/// of quote, dash and ellipsis.
fn core(text: &str, line: fn(&str) -> &str) -> String {
    let mut out = String::with_capacity(text.len());
    for l in text.split(['\n', '\r', '\u{2028}', '\u{2029}', '\u{b}']) {
        for c in line(l).chars() {
            match c {
                '‘' | '’' | '‚' | '′' => out.push('\''),
                '“' | '”' | '„' | '″' => out.push('"'),
                '–' | '—' | '−' | '‐' | '‑' | '-' if out.ends_with('-') => {}
                '–' | '—' | '−' | '‐' | '‑' => out.push('-'),
                '…' => out.push_str("..."),
                // Soft hyphens, joiners, direction marks, emoji variants, objects in the text.
                '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' => {}
                '\u{2060}'..='\u{2069}' | '\u{fe0e}' | '\u{fe0f}' | '\u{feff}' | '\u{fffc}' => {}
                c if c.is_whitespace() || c.is_control() || DRAWN.contains(c) => {}
                c => out.push(c),
            }
        }
    }
    out
}

/// Whether `a` and `b` hold the same words in the same order, whatever their spacing, list
/// numbers and quote style.
pub fn same(a: &str, b: &str) -> bool {
    WAYS.iter().any(|w| core(a, *w) == core(b, *w))
}
/// Whether nearly every word of `part` is in `whole`, in order.
fn follows(whole: &str, part: &str, line: fn(&str) -> &str) -> bool {
    let (mut rest, mut found, mut total) = (whole, 0, 0);
    for word in part.lines().flat_map(|l| line(l).split_whitespace()) {
        let word = core(word, |w| w);
        if word.is_empty() {
            continue;
        }
        total += 1;
        if let Some(at) = rest.find(&word) {
            rest = &rest[at + word.len()..];
            found += 1
        }
    }
    total > 0 && found * 10 >= total * 9
}
/// Whether two copies of one selection hold the same words, give or take a few an app adds,
/// such as a picture's description.
pub fn alike(a: &str, b: &str) -> bool {
    WAYS.iter().any(|w| {
        let (x, y) = (core(a, *w), core(b, *w));
        x == y || follows(&x, b, *w) && follows(&y, a, *w)
    })
}

/// Whether a field that read `before`, with `old` selected, now reads `now` because `new` took
/// its place and nothing else changed. The app may adjust the new text a little as it takes it,
/// but the text on either side must be as it was.
pub fn landed(before: &str, old: &str, new: &str, now: &str) -> bool {
    WAYS.iter()
        .any(|w| landed_as(before, old, new, now, *w, false))
}
/// As [`landed`], for putting an app's own words back: nothing may be added or missing.
pub fn returned(before: &str, old: &str, new: &str, now: &str) -> bool {
    WAYS.iter()
        .any(|w| landed_as(before, old, new, now, *w, true))
}
fn landed_as(
    before: &str,
    old: &str,
    new: &str,
    now: &str,
    line: fn(&str) -> &str,
    exact: bool,
) -> bool {
    let (whole, now, new_core) = (core(before, line), core(now, line), core(new, line));
    // A selection starting partway along a line can look like it starts with a list's number.
    let inline = |s: &str| core(&format!("\u{200b}{s}"), line);
    // Nor is the next item's number, read along at its end, part of it.
    let ways = |s: &str| [core(s, line), inline(s), core(untailed(s), line)];
    let news = ways(new);
    ways(old).iter().any(|old| {
        !old.is_empty()
            && whole.match_indices(old.as_str()).any(|(at, _)| {
                let (head, tail) = (&whole[..at], &whole[at + old.len()..]);
                now.len() >= head.len() + tail.len()
                    && now.starts_with(head)
                    && now.ends_with(tail)
                    && {
                        let middle = &now[head.len()..now.len() - tail.len()];
                        news.iter().any(|new| middle == new)
                            || !exact
                                && middle != old
                                && middle.len() <= new_core.len() * 3 / 2 + 64
                                && follows(middle, new, line)
                    }
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_an_editor_shows_text_is_not_a_change() {
        let sent = "Hello all,\n\nPlease do these:\n1. one thing\n2. two things\n\nThanks";
        // Chromium leaves blank lines out.
        assert!(same(
            sent,
            "Hello all,\nPlease do these:\n1. one thing\n2. two things\nThanks"
        ));
        // A list's numbers may be drawn rather than written, or between tabs.
        assert!(same(
            sent,
            "Hello all,\nPlease do these:\none thing\ntwo things\nThanks"
        ));
        assert!(same("1. one\n2. two", "\t1\tone\n\t2\ttwo"));
        assert!(same("• a\n  ◦ b", "a\nb"));
        assert!(same("a) one\niv. four", "one\nfour"));
        assert!(same("It's \"fine\"...", "It’s “fine”…"));
        assert!(same("a -- b", "a — b"));
        assert!(same("நன்றி, 你好 👋\u{fe0f}", "நன்றி,\u{a0}你好 👋"));
        assert!(same("שלום \u{200f}עולם", "שלום עולם"));
    }
    #[test]
    fn a_different_text_is_a_change() {
        for (a, b) in [
            ("send it on Monday", "send it on"),
            ("send it on Monday", "send it on Monday now"),
            ("Ann paid Bob", "Bob paid Ann"),
            ("pay 10", "pay 100"),
            ("yes", "no"),
            ("in 2024. Then", "Then"),
            ("Is it done?", "Is it done"),
        ] {
            assert!(!same(a, b), "{a:?} {b:?}");
        }
    }
    #[test]
    fn a_few_extra_words_are_alike() {
        let text = "Thanks for the report, it looks great to me today";
        assert!(alike(text, &format!("{text} smiling")));
        assert!(!alike(
            text,
            "Something else entirely is on the clipboard here"
        ));
        assert!(!alike(text, ""));
    }
    #[test]
    fn an_edit_landed_only_when_the_rest_is_untouched() {
        let before = "Hi Ann,\n\nplese send it.\n\nThanks";
        let ok = |now| {
            landed(
                before,
                "plese send it.",
                "Please send it to me:\n1. today",
                now,
            )
        };
        assert!(ok("Hi Ann,\nPlease send it to me:\n1. today\nThanks"));
        assert!(ok("Hi Ann,\nPlease send it to me:\ntoday\nThanks"));
        assert!(!ok(before), "nothing happened yet");
        assert!(
            !ok("Hi Ann,\nPlease send it to me:\n1. today"),
            "the end went"
        );
        assert!(!ok("Hi Bob,\nPlease send it to me:\n1. today\nThanks"));
        assert!(!ok("Hi Ann,\nPlease\nThanks"), "cut short");
        assert!(!ok(""));
        // The same words appear twice; either may be the one replaced.
        assert!(landed("a b a", "a", "c", "a b c"));
        assert!(!landed("a b a", "a", "c", "c b c"));
        // Selected from the middle of a line, after "version".
        assert!(landed(
            "version 2. next",
            "2. next",
            "3 later",
            "version 3 later"
        ));
        // One word fixed: the old text must not pass for the new.
        let old = "one two three four five six seven eight nine ten elevn";
        let new = "one two three four five six seven eight nine ten eleven";
        assert!(!landed(old, old, new, old));
        assert!(landed(old, old, new, new));
    }
    #[test]
    fn the_next_items_number_is_left_out() {
        assert_eq!(untailed("one item2. "), "one item");
        assert_eq!(untailed("one item12)\n"), "one item");
        for kept in [
            "one item2.",
            "in 2026.",
            "version 2 ",
            "one. ",
            "year 12026. ",
        ] {
            assert_eq!(untailed(kept), kept);
        }
    }
    #[test]
    fn undoing_leaves_nothing_behind() {
        let (was, new) = ("Hi. One item, thanks", "Hi. One thing, thanks");
        assert!(returned(new, "One thing, thanks", "One item, thanks", was));
        let left = "Hi. One item, thankss";
        assert!(!returned(
            new,
            "One thing, thanks",
            "One item, thanks",
            left
        ));
    }
    #[test]
    fn items_run_together_are_still_a_list() {
        // Chromium reads a selected list without its line breaks, but the field with them.
        let read = "Do these:\n1. one item2. two items◦ nested";
        let field = "Hi,\nDo these:\n1. one item\n2. two items\n◦ nested\nThanks";
        let copied = "Do these:\n\n1. one item\n2. two items\n  - nested";
        assert!(alike(copied, read) && same(copied, read));
        let new = "Do these:\n\n1. one thing\n2. two things\n  - nested";
        let after = "Hi,\nDo these:\n1. one thing\n2. two things\n◦ nested\nThanks";
        assert!(landed(field, read, new, after));
        assert!(!landed(field, read, new, field));
        assert!(!landed(field, read, new, &after.replace("Thanks", "")));
        // Undo, from and to text read the same way.
        let now = "Do these:\n1. one thing2. two things◦ nested";
        assert!(landed(after, now, read, field));
        assert!(!landed(after, now, read, after));
    }
}
