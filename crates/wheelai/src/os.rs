//! The words that name this system's keys, places and tools, so the rest of the app reads the
//! same on macOS and Windows.

const fn pick(mac: &'static str, win: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { win }
}

pub const COPIED: &str = pick("Copied. Paste it with ⌘V.", "Copied. Paste it with Ctrl+V.");
pub const WHEEL_HINT: &str = pick(
    "Choose an action · esc to close",
    "Choose an action · Esc to close",
);
pub const SEARCH_HINT: &str = pick(
    "↑↓ choose · return run · esc cancel",
    "↑↓ choose · Enter run · Esc cancel",
);
pub const LIST_HINT: &str = pick(
    "↑↓ choose · return translate · esc cancel",
    "↑↓ choose · Enter translate · Esc cancel",
);
/// How a multi-line field, such as a prompt, is saved from the keyboard.
pub const SAVE_HINT: &str = pick("⌘Return saves.", "Ctrl+Enter saves.");
/// Where a person types the commands that install a provider.
pub const SHELL: &str = pick("Terminal", "PowerShell");
pub const STAYS: &str = pick(
    "WheelAI keeps running in the menu bar.",
    "WheelAI keeps running from the taskbar corner.",
);
/// The switch for WheelAI's icon beside the clock.
pub const ICON: &str = pick("Show in menu bar", "Show in system tray");
pub const ICON_NOTE: &str = pick(
    "When off, WheelAI keeps running. Open it from Applications to get back here.",
    "When off, WheelAI keeps running. Open it from the Start menu to get back here.",
);
pub const ICON_FAILED: &str = pick(
    "macOS didn't show the icon. Try again.",
    "Windows didn't show the icon. Try again.",
);
pub const APP_FOLDERS: &str = pick("Applications folders", "Start menu");
pub const CHORD: &str = pick(
    "Use Control, Alt or Command with a key",
    "Use Ctrl, Alt or Win with a key",
);
pub const LOGIN_FAILED: &str = pick(
    "macOS didn't change Open at login. Try again.",
    "Windows didn't change Open at login. Try again.",
);
pub const NEEDS_INSTALL: &str = pick(
    "Available once WheelAI is installed in Applications.",
    "Available once WheelAI is installed.",
);
/// An app the previews show as kept out.
pub const PREVIEW_SKIPPED: &str = pick("com.apple.Terminal", "notepad.exe");
