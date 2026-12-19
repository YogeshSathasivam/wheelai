//! Terminals run what is pasted into them: a line break in a result would run a command, as
//! surely as pressing Return. WheelAI never edits them, on either system, whatever the
//! exclusions say.

pub(crate) const REFUSED: &str = "WheelAI doesn't edit terminals";

/// Terminal apps by macOS bundle ID, Windows executable name or Windows window class.
const TERMINALS: &[&str] = &[
    // macOS bundle IDs.
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "dev.warp.Warp-Stable",
    "dev.warp.Warp-Preview",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "io.alacritty",
    "com.github.wez.wezterm",
    "co.zeit.hyper",
    "com.mitchellh.ghostty",
    "org.tabby",
    // Windows executables.
    "WindowsTerminal.exe",
    "OpenConsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "powershell_ise.exe",
    "pwsh.exe",
    "wsl.exe",
    "bash.exe",
    "mintty.exe",
    "wezterm-gui.exe",
    "alacritty.exe",
    "kitty.exe",
    "Hyper.exe",
    "Tabby.exe",
    "putty.exe",
    "kitty_portable.exe",
    "MobaXterm.exe",
    "ConEmu.exe",
    "ConEmu64.exe",
    "Warp.exe",
    // Windows window classes.
    "ConsoleWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "PseudoConsoleWindow",
    "VirtualConsoleClass",
    "PuTTY",
];
/// The class web terminals (xterm.js: VS Code, Hyper, browser shells) give the field that
/// takes their typing.
const WEB_TERMINAL_CLASS: &str = "xterm-helper-textarea";

/// Whether any of an app's names (bundle ID, executable, window class) is a terminal's.
pub(crate) fn is_terminal(names: &[&str]) -> bool {
    names.iter().any(|n| {
        let n = n.trim();
        !n.is_empty() && TERMINALS.iter().any(|t| t.eq_ignore_ascii_case(n))
    })
}
/// Whether a field's class list marks it as a web terminal's input.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn is_web_terminal(classes: &str) -> bool {
    classes
        .split_whitespace()
        .any(|c| c.eq_ignore_ascii_case(WEB_TERMINAL_CLASS))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminals_are_matched_by_any_name_whatever_the_case() {
        assert!(is_terminal(&["Terminal", "com.apple.Terminal", "Terminal"]));
        assert!(is_terminal(&["", "", "windowsterminal.exe"]));
        assert!(is_terminal(&["CASCADIA_HOSTING_WINDOW_CLASS"]));
        assert!(is_terminal(&[" pwsh.exe "]));
        assert!(!is_terminal(&["Notepad", "", "notepad.exe"]));
        assert!(!is_terminal(&["", ""]));
        assert!(!is_terminal(&["com.apple.TextEdit"]));
    }
    #[test]
    fn web_terminals_are_found_by_class() {
        assert!(is_web_terminal("xterm-helper-textarea"));
        assert!(is_web_terminal("monaco xterm-helper-textarea focus"));
        assert!(!is_web_terminal("xterm-helper"));
        assert!(!is_web_terminal(""));
    }
}
