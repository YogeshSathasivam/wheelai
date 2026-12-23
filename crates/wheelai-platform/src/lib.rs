/// An installed app someone can keep WheelAI out of.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// The name Finder shows.
    pub name: String,
    /// Its bundle ID, which exclusions are kept by.
    pub id: String,
    /// Where the app is, for its icon.
    pub path: String,
}
/// The screen the mouse is on, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Screen {
    /// Where the mouse is, from the screen's top left.
    pub mouse: (f32, f32),
    pub size: (f32, f32),
    /// Which screen it is: where it starts among the others.
    pub origin: (i32, i32),
    /// How far the menu bar, the Dock or the taskbar reaches in from the top and bottom.
    pub taken: Taken,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taken {
    pub top: f32,
    pub bottom: f32,
}
mod monaco;
mod terminals;
/// Text as apps store it back: some turn line breaks into `\r` or spaces into no-break spaces.
pub(crate) fn plain(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\u{a0}', " ")
}
/// The field still holds the original: the edit went nowhere.
pub(crate) const IGNORED: &str = "This app didn't take the edit";
/// The field changed, but not into the edit.
pub(crate) const UNSURE: &str = "Check your text";
/// How long an app gets to show an edit of `text`. Long text takes longer, and so does the first
/// formatted paste in a Cocoa app, which starts WebKit to read it.
pub(crate) fn patience(text: &str, formatted: bool) -> std::time::Duration {
    std::time::Duration::from_millis(match (formatted, text.len() > 1000) {
        (true, _) => 8000,
        (_, true) => 4000,
        _ => 1500,
    })
}
/// Whether the page at `url` lets a selection's own formatting into what's pasted over it, as
/// Teams does in its app and in browsers: bold, italic or a colour the selection starts with
/// spreads over the whole paste, and a pasted link goes on the selected words instead of
/// replacing them. At a caret it pastes as any app does, so there the selection is emptied
/// first, by pasting [`NOTHING`] over it.
pub(crate) fn spreads_format(url: &str) -> bool {
    let host = url.strip_prefix("https://").unwrap_or_default();
    let host = host.split(['/', '?', '#', ':']).next().unwrap_or_default();
    [
        "teams.microsoft.com",
        "teams.cloud.microsoft",
        "teams.live.com",
    ]
    .contains(&host)
}
pub(crate) const NOTHING: &str = "<p></p>";
/// How long an app gets when only the formatting changes, which the words can't show.
pub(crate) const UNSEEN: std::time::Duration = std::time::Duration::from_millis(1500);
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(test)]
mod tests {
    use super::*;
    /// Teams' own pages, and no page that only mentions them.
    #[test]
    fn teams_is_known_by_its_address() {
        for teams in [
            "https://teams.microsoft.com",
            "https://teams.microsoft.com/v2/?clientType=pwa",
            "https://teams.cloud.microsoft/#/conversations",
            "https://teams.live.com:443/v2",
            "https://teams.live.com?chat=1",
        ] {
            assert!(spreads_format(teams), "{teams}");
        }
        for other in [
            "",
            "teams.microsoft.com",
            "http://teams.microsoft.com",
            "https://teams.microsoft.com.example.com/",
            "https://example.com/teams.microsoft.com",
            "https://example.com/?u=https://teams.microsoft.com",
            "https://myteams.microsoft.com",
            "https://outlook.office.com/mail/",
        ] {
            assert!(!spreads_format(other), "{other}");
        }
    }
    #[test]
    fn a_long_or_formatted_edit_gets_longer_to_show() {
        let long = "word ".repeat(300);
        assert!(patience("Hi", false) < patience(&long, false));
        assert!(patience(&long, false) < patience("Hi", true));
    }
}
