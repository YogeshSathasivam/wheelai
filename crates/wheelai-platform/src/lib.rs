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
    /// How far the menu bar, the Dock or the taskbar reaches in from each side.
    pub taken: Taken,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taken {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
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
