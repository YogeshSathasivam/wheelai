//! The About page: the version, who made WheelAI, and what it reads, sends and keeps.
use super::*;
use crate::mascot::orbit;
use crate::ui::*;
use rune::{El, col, el, text};

/// Who made WheelAI, with a link to the website.
const AUTHOR: (&str, &str) = ("Yogesh", "https://yogeshdesign.com/");
fn link(p: Paint, words: &str, url: &'static str, label: String) -> El {
    text(words.to_string())
        .font(SMALL)
        .color(p.accent_text)
        .href(url)
        .label(label)
        .help(url)
}
fn credit(p: Paint) -> El {
    line()
        .key("credit")
        .gap(4.)
        .mt(2.)
        .child(note(p, "Written with ❤️ by"))
        .child(link(
            p,
            AUTHOR.0,
            AUTHOR.1,
            format!("{}, {}", AUTHOR.0, AUTHOR.1),
        ))
}
/// WheelAI's own website, shown by its address.
fn website(p: Paint) -> El {
    let shown = update::WEBSITE
        .trim_start_matches("https://")
        .trim_end_matches('/');
    link(
        p,
        shown,
        update::WEBSITE,
        format!("WheelAI website, {shown}"),
    )
    .key("website")
}
pub fn page(s: &State, p: Paint) -> Page {
    let (mood, cheer) = tips::boop(s.boops);
    Page::new()
        .child(
            line()
                .gap(18.)
                .child(tips::tappable(
                    orbit(88., mood).square().cheer(cheer).boop(s.boops).el(),
                ))
                .child(who(s, p)),
        )
        .child(privacy(s, p))
        .child(note(
            p,
            "AI names and logos belong to their owners and only show which service you're using. WheelAI isn't affiliated with them.",
        ))
}
/// The name, the version, who made it and where to find more.
fn who(s: &State, p: Paint) -> El {
    let said = tips::boop_words(s.boops).filter(|_| s.boop_at.is_some());
    let mut who = col()
        .gap(3.)
        .child(text("WheelAI").font(HEADLINE).color(p.t.text))
        .child(note(
            p,
            format!(
                "Version {} · {}",
                update::VERSION,
                if update::RELEASED {
                    "Open source, MIT License"
                } else {
                    "Development build"
                }
            ),
        ))
        .child(credit(p))
        .child(website(p));
    // A tapping milestone gets a word from Orbit.
    if let Some(words) = said {
        who = who.child(
            text(words)
                .key(format!("said-{}", s.boops))
                .font(LABEL)
                .color(p.accent_text)
                .mt(4.)
                .transition(pop()),
        )
    }
    who
}
/// What WheelAI reads, sends and keeps.
fn privacy(s: &State, p: Paint) -> El {
    let kept = if s.settings.keep_history {
        let days = history_page::days(s.settings.history_days);
        item(
            p,
            format!("Results kept for {days}, on this computer only"),
            "Copy or delete them on the History page, or turn it off there. No clipboard monitoring, keystroke logging or analytics.",
            el(),
        )
    } else {
        item(
            p,
            "Nothing kept",
            "No history, clipboard monitoring, keystroke logging or analytics.",
            el(),
        )
    };
    group(
        p,
        "privacy",
        "Privacy",
        [
            item(
                p,
                "Only what you select",
                "Text is read when you use a shortcut and sent to your chosen AI for that one rewrite.",
                el(),
            ),
            kept,
            item(
                p,
                "Locked-down AI",
                "Every AI gets only the instruction and the selected text: no tools, web search or access to your files. Keys stay in your system's password store.",
                el(),
            ),
            item(p, "Password fields", "Never read.", el()),
            item(
                p,
                "Update checks",
                "Ask GitHub for the latest release. Nothing about you or your text is sent.",
                el(),
            ),
        ],
    )
}
