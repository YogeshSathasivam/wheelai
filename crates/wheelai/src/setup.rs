//! Windows setup and uninstall through Rune's per-user installer, before anything else runs.
//! A double-clicked `setup.exe` installs into `%LOCALAPPDATA%\Programs\WheelAI`, adds the Start
//! menu shortcut and the entry in Settings ▸ Apps, and opens WheelAI. `--uninstall` (from
//! Settings ▸ Apps) also takes WheelAI out of the apps that start with Windows and deletes the
//! history; preferences stay unless `--purge` is given.
use crate::{login, update};
use rune_update::win_install::{ProductSpec, read_overlay_from_path, run_if_asked_with_product};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

/// The Start menu shortcut's AppUserModelID, the Settings ▸ Apps entry and the single-instance
/// name: the bundle id in `rune.toml`, which `rune bundle` writes into `setup.exe`.
pub const APP_ID: &str = "app.wheelai.desktop";
const TITLE: &str = "WheelAI Setup";

fn product() -> ProductSpec {
    let mut p = ProductSpec::new("WheelAI", APP_ID, "wheelai.exe", update::VERSION)
        .with_folder("WheelAI")
        // No URL scheme and no file types: WheelAI opens nothing but itself.
        .with_scheme("")
        .with_publisher("WheelAI")
        .with_homepage(update::WEBSITE)
        .with_protected_data_dirs(data_dir().into_iter().collect());
    p.notification_icon = String::new();
    p
}
/// The folder holding WheelAI's preferences, which `--uninstall --purge` removes.
fn data_dir() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("app", "WheelAI", "WheelAI")?;
    dirs.config_dir().parent().map(PathBuf::from)
}

/// What a new version is run with to put itself in place of the installed one (`update/win.rs`).
pub const UPDATE: &str = "--update";
/// Installs this new version with `args`. Rune's installer closes the installed WheelAI first and
/// opens the new one only at the end, so if it fails, this opens the one that's still installed.
fn update(exe: &Path, args: &[OsString]) -> bool {
    let ok = Command::new(exe)
        .args(["--install-windows", "--quiet"])
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    let opens = !args.iter().any(|a| a == "--no-launch");
    if let (false, true, Some(home)) = (ok, opens, login::home()) {
        // Not from the update's own folder, which the WheelAI it opens clears.
        let _ = Command::new(home.join("wheelai.exe"))
            .current_dir(&home)
            .spawn();
    }
    ok
}

/// Handles setup, updates and uninstall, which exit here, and otherwise names this process for the
/// taskbar before any window opens.
pub fn run() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let first = args.first().and_then(|a| a.to_str());
    let exe = std::env::current_exe().ok();
    // A double-clicked setup.exe: WheelAI with the install attached.
    let setup = args.is_empty()
        && exe
            .as_ref()
            .is_some_and(|e| matches!(read_overlay_from_path(e), Ok(Some(_))));
    if (setup || first == Some("--install-windows"))
        && !wheelai_ai::windows_build().is_some_and(|(build, _)| build >= 22000)
    {
        wheelai_platform::alert(TITLE, "WheelAI needs Windows 11.");
        std::process::exit(1);
    }
    if let (true, Some(exe)) = (setup, &exe) {
        // Rune's installer reports failures only on a console, which a windowed app hasn't, so
        // setup runs it again quietly and says when it fails.
        let ok = Command::new(exe)
            .arg("--quiet")
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            wheelai_platform::alert(
                TITLE,
                "WheelAI couldn't be installed. Quit WheelAI if it's open, then run setup again.",
            );
        }
        std::process::exit(if ok { 0 } else { 1 });
    }
    if let (Some(UPDATE), Some(exe)) = (first, &exe) {
        std::process::exit(if update(exe, &args[1..]) { 0 } else { 1 });
    }
    if first == Some("--uninstall") {
        let _ = rune::login_item::set_enabled(false);
        crate::history::uninstall();
    }
    run_if_asked_with_product(|| Some(product()), data_dir);
    // A build outside the install folder keeps Windows' own identity, apart from the app.
    if login::installed() {
        wheelai_platform::set_app_user_model_id(APP_ID)
    }
}
