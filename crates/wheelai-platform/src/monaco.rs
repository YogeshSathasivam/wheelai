//! VS Code's editor (Monaco, also in github.dev and other web apps) shows assistive apps only
//! part of a long selection. Past two pages, or past 1,000 characters until it sees a screen
//! reader, it puts "…" in place of the middle. Pasting a rewrite of that over the real selection
//! would delete text WheelAI never read, so such a read is refused, on both systems.
//!
//! With its accessibility support off (or "auto" with no screen reader), it shows them nothing:
//! an empty field, or in Safari the word `vscode-placeholder`, whatever is selected. Then WheelAI
//! says how to turn it on rather than "Select some text first".

pub(crate) const REFUSED: &str = "Select a shorter passage";
pub(crate) const HIDDEN: &str = "In VS Code, set Editor: Accessibility Support to on";
/// The classes of the element Monaco takes typing in: its text area, or its newer EditContext.
const CLASSES: &[&str] = &["inputarea", "native-edit-context"];

/// Whether a field with these DOM classes is Monaco's.
pub(crate) fn editor(classes: &str) -> bool {
    classes
        .split_whitespace()
        .any(|c| CLASSES.iter().any(|m| c.eq_ignore_ascii_case(m)))
}
/// Whether `text`, read from a field with these DOM classes, may be only part of the selection.
pub(crate) fn partial(classes: &str, text: &str) -> bool {
    editor(classes) && text.contains('\u{2026}')
}
/// Whether a field with these DOM classes is Monaco with its accessibility support off: `text`
/// is all it shows, the selection or the whole field.
pub(crate) fn hidden(classes: &str, text: &str) -> bool {
    let text = text.trim();
    editor(classes) && (text.is_empty() || text == "vscode-placeholder")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elided_monaco_selections_are_refused() {
        let area = "inputarea monaco-mouse-cursor-text";
        assert!(partial(area, "fn main() {\u{2026}}"));
        assert!(partial(
            "native-edit-context",
            "first page\u{2026}last page"
        ));
        assert!(!partial(area, "A whole selection"));
        // Anywhere else an ellipsis is just text.
        assert!(!partial("", "Wait\u{2026}"));
    }
    #[test]
    fn monaco_without_accessibility_says_how_to_turn_it_on() {
        let area = "inputarea monaco-mouse-cursor-text";
        assert!(hidden(area, ""));
        assert!(hidden("native-edit-context", " \n"));
        assert!(hidden(area, "vscode-placeholder"));
        assert!(!hidden(area, "A whole selection"));
        // Any other empty field is just empty.
        assert!(!hidden("", ""));
        assert!(!hidden("comment-box", "vscode-placeholder"));
    }
}
