//! VS Code's editor (Monaco, also in github.dev and other web apps) shows assistive apps only
//! part of a long selection. Past two pages, or past 1,000 characters until it sees a screen
//! reader, it puts "…" in place of the middle; with its accessibility support off, macOS may get
//! the word `vscode-placeholder` instead. Pasting a rewrite of that over the real selection would
//! delete text WheelAI never read, so such a read is refused, on both systems.

pub(crate) const REFUSED: &str = "Select a shorter passage";
/// The classes of the element Monaco takes typing in: its text area, or its newer EditContext.
const CLASSES: &[&str] = &["inputarea", "native-edit-context"];

/// Whether `text`, read from a field with these DOM classes, may be only part of the selection.
pub(crate) fn partial(classes: &str, text: &str) -> bool {
    let monaco = classes
        .split_whitespace()
        .any(|c| CLASSES.iter().any(|m| c.eq_ignore_ascii_case(m)));
    monaco && (text.contains('\u{2026}') || text.trim() == "vscode-placeholder")
}

#[cfg(test)]
mod tests {
    use super::partial;
    #[test]
    fn elided_monaco_selections_are_refused() {
        let area = "inputarea monaco-mouse-cursor-text";
        assert!(partial(area, "fn main() {\u{2026}}"));
        assert!(partial(
            "native-edit-context",
            "first page\u{2026}last page"
        ));
        assert!(partial(area, "vscode-placeholder"));
        assert!(!partial(area, "A whole selection"));
        // Anywhere else an ellipsis is just text.
        assert!(!partial("", "Wait\u{2026}"));
        assert!(!partial("comment-box", "vscode-placeholder"));
    }
}
