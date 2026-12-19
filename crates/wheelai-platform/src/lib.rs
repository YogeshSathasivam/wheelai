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
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod monaco;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod terminals;
/// Text as apps store it back: some turn line breaks into `\r` or spaces into no-break spaces.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn plain(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\u{a0}', " ")
}
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
