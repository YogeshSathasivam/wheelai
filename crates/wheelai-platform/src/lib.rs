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
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
