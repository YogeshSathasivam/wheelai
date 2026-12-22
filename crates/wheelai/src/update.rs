//! Automatic updates from GitHub Releases. A release build checks the latest release, downloads
//! the macOS zip, verifies its SHA-256, bundle ID, version and code signature, swaps it in place
//! of the installed app and asks for a restart. Windows stages and verifies its zip the same way
//! and installs it on restart or quit (`update/win.rs`). Development builds only show their
//! version. Every step fails closed: anything unexpected leaves the installed app alone.
use super::*;
#[cfg(windows)]
mod win;
#[cfg(target_os = "macos")]
use std::{path::Path, process::Command};

/// The GitHub repository releases come from.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub const REPO: &str = "YogeshSathasivam/wheelai";
/// WheelAI's website, linked from About and the Windows Settings ▸ Apps entry.
pub const WEBSITE: &str = "https://wheelai.yogeshdesign.com/";
/// The version this build was released as, or the workspace version for local builds.
pub const VERSION: &str = match option_env!("WHEELAI_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
/// Whether this build came from the release workflow, which is what can update itself.
pub const RELEASED: bool = option_env!("WHEELAI_VERSION").is_some();
/// How long between checks while WheelAI keeps running.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Update {
    #[default]
    Idle,
    Checking,
    Current,
    /// The newer version is installed; it runs after a restart.
    Ready(String),
    Failed(&'static str),
    /// A development build or a system without updates yet.
    Unsupported,
}

/// Who asked for a check, and so where its outcome shows. Later ones count for more: asking
/// while the timer's check is under way still gets an answer.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
pub enum Ask {
    /// WheelAI itself: only a new version is worth saying.
    #[default]
    Timer,
    /// Check now: the window says how it went.
    Settings,
    /// The menu: Orbit's message says it, since the window may be closed.
    Menu,
}

impl State {
    /// Checks for a newer release in the background and installs it.
    pub fn check_update(&mut self, ask: Ask) {
        if !supported() {
            self.update = Update::Unsupported;
            self.update_ask = ask;
            self.say_update();
            return;
        }
        if self.update == Update::Checking {
            if ask > self.update_ask {
                self.update_ask = ask;
                self.say_update()
            }
            return;
        }
        self.update_ask = ask;
        if matches!(self.update, Update::Ready(_)) {
            self.say_update();
            return;
        }
        self.update = Update::Checking;
        self.update_menu();
        self.say_update();
        let h = self.handle();
        std::thread::spawn(move || {
            let result = run();
            h.update(move |s, tx| {
                tx.animated();
                s.update = match result {
                    Ok(Some(v)) => {
                        s.status = ready_words(&v);
                        Update::Ready(v)
                    }
                    Ok(None) => {
                        if s.update_ask > Ask::Timer {
                            s.status = "WheelAI is up to date".into()
                        }
                        Update::Current
                    }
                    Err(e) => {
                        if s.update_ask > Ask::Timer {
                            s.status = e.into()
                        }
                        Update::Failed(e)
                    }
                };
                s.update_menu();
                s.say_update()
            });
        });
    }
    /// Says where a check asked for from the menu stands, in Orbit's message, unless that would
    /// cover an action, its result or the wheel.
    fn say_update(&mut self) {
        use workflow::Stage;
        let free = matches!(
            self.stage,
            Stage::Hidden | Stage::Floating | Stage::Note | Stage::Fix
        );
        if self.update_ask != Ask::Menu || !free {
            return;
        }
        let words = match &self.update {
            Update::Current => "WheelAI is up to date".into(),
            Update::Ready(v) => ready_words(v),
            _ => self.update_note(),
        };
        self.message(&words)
    }
    /// Quits and opens WheelAI again once this process has gone, on the new version if one is
    /// waiting.
    pub fn restart(&mut self) {
        // The new version installs itself once this copy closes, then opens.
        #[cfg(windows)]
        if matches!(self.update, Update::Ready(_)) {
            if win::apply(true) {
                self.wind_down();
                self.handle().quit()
            } else {
                self.cant_restart()
            }
            return;
        }
        #[cfg(target_os = "macos")]
        if let Some(app) = bundle() {
            let spawned = Command::new("/bin/sh")
                .args([
                    "-c",
                    "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$0\"",
                ])
                .arg(&app)
                .arg(std::process::id().to_string())
                .spawn();
            if spawned.is_ok() {
                self.wind_down();
                self.handle().quit()
            } else {
                self.cant_restart()
            }
            return;
        }
        self.wind_down();
        self.handle().relaunch()
    }
    fn cant_restart(&mut self) {
        const WORDS: &str = "Couldn't restart. Quit and open WheelAI again.";
        self.status = WORDS.into();
        self.message(WORDS)
    }
    /// On Windows a verified update installs as WheelAI quits, so the next launch runs it, as
    /// on macOS where it's already in place. Runs at most once, after a restart's own install.
    pub fn finish_update(&self) {
        #[cfg(windows)]
        if matches!(self.update, Update::Ready(_)) {
            win::apply(false);
        }
    }
    /// What the Settings page says about updates.
    pub fn update_note(&self) -> String {
        match &self.update {
            Update::Unsupported if !RELEASED => {
                "A development build. Releases from GitHub update themselves.".into()
            }
            Update::Unsupported => "Automatic updates aren't available on this system yet.".into(),
            Update::Checking => "Checking for updates…".into(),
            Update::Ready(v) => format!("WheelAI {v} is installed. Restart to use it."),
            Update::Failed(e) => (*e).into(),
            Update::Current => "You have the latest version.".into(),
            Update::Idle if self.settings.auto_update => {
                "Checks GitHub every few hours and installs new versions.".into()
            }
            Update::Idle => "Check for new versions on GitHub.".into(),
        }
    }
}

/// What says an update is installed; `status::Fix` offers Restart beside it.
fn ready_words(version: &str) -> String {
    format!("WheelAI {version} is ready. {RESTART}")
}
/// How words about a waiting update end.
pub const RESTART: &str = "Restart to use it.";

/// A release build running from an installed app bundle on macOS, or from the folder setup
/// installs it in on Windows.
fn supported() -> bool {
    #[cfg(target_os = "macos")]
    return RELEASED && bundle().is_some();
    #[cfg(windows)]
    return RELEASED && login::installed();
    #[cfg(not(any(target_os = "macos", windows)))]
    false
}
/// Clears an update staged by an earlier run of WheelAI.
pub fn tidy() {
    #[cfg(windows)]
    if supported() {
        win::tidy()
    }
}

/// `1.2.3` from `v1.2.3` or `1.2.3-beta`, for comparing versions.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut parts = v.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

#[cfg(windows)]
fn run() -> Result<Option<String>, &'static str> {
    win::run()
}
#[cfg(not(any(target_os = "macos", windows)))]
fn run() -> Result<Option<String>, &'static str> {
    Err("Automatic updates aren't available on this system yet.")
}

/// The installed `WheelAI.app` this process runs from.
#[cfg(target_os = "macos")]
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension()? == "app" && exe.parent()?.ends_with("Contents/MacOS")).then(|| app.into())
}

#[cfg(target_os = "macos")]
fn run() -> Result<Option<String>, &'static str> {
    let app = bundle().ok_or("WheelAI isn't running from an installed app")?;
    let feed = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    install(&feed, &prefix, &app, VERSION)
}

/// Fetches `feed` (a GitHub release as JSON) and, when it is newer than `current`, installs its
/// macOS zip over `app`. Downloads must start with `prefix`. Returns the installed version.
#[cfg(target_os = "macos")]
fn install(
    feed: &str,
    prefix: &str,
    app: &Path,
    current: &str,
) -> Result<Option<String>, &'static str> {
    const OFFLINE: &str = "Couldn't reach GitHub to check for updates.";
    let release: serde_json::Value =
        serde_json::from_slice(&fetch(feed, None).map_err(|_| OFFLINE)?)
            .map_err(|_| "GitHub sent an unexpected reply.")?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let version = tag.trim_start_matches('v').to_string();
    if parse(&version).is_none() {
        return Err("GitHub sent an unexpected reply.");
    }
    if !newer(&version, current) {
        return Ok(None);
    }
    let zip_name = format!("WheelAI-{version}-macos.zip");
    let asset = |name: &str| {
        release["assets"]
            .as_array()?
            .iter()
            .find(|a| a["name"] == name)?["browser_download_url"]
            .as_str()
            .filter(|url| url.starts_with(prefix))
            .map(str::to_string)
    };
    const MISSING: &str = "The latest release has no macOS download yet.";
    let zip_url = asset(&zip_name).ok_or(MISSING)?;
    let sum_url = asset(&format!("{zip_name}.sha256")).ok_or(MISSING)?;

    // Stage beside the app so the final swap is a rename on one volume.
    let parent = app.parent().ok_or("WheelAI isn't installed in a folder")?;
    let stage = tempfile::Builder::new()
        .prefix(".WheelAI-update-")
        .tempdir_in(parent)
        .map_err(|_| "Can't write to the folder WheelAI is installed in.")?;
    let zip = stage.path().join(&zip_name);
    const DOWNLOAD: &str = "The update didn't download. WheelAI will try again later.";
    fetch(&zip_url, Some(&zip)).map_err(|_| DOWNLOAD)?;
    let sums = fetch(&sum_url, None).map_err(|_| DOWNLOAD)?;
    let want = String::from_utf8_lossy(&sums)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    const DAMAGED: &str = "The update was damaged in transit, so it wasn't installed.";
    if want.len() != 64 || sha256(&zip).ok_or(DAMAGED)? != want {
        return Err(DAMAGED);
    }

    let unpacked = stage.path().join("unpacked");
    tool(
        Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&zip)
            .arg(&unpacked),
    )
    .ok_or(DAMAGED)?;
    let new = unpacked.join(app.file_name().ok_or(DAMAGED)?);
    const FOREIGN: &str = "The update isn't a WheelAI build, so it wasn't installed.";
    if new.is_symlink() || !new.join("Contents/MacOS").is_dir() {
        return Err(FOREIGN);
    }
    if plist(&new, "CFBundleIdentifier") != plist(app, "CFBundleIdentifier")
        || plist(&new, "CFBundleShortVersionString").as_deref() != Some(version.as_str())
    {
        return Err(FOREIGN);
    }
    verify(app, &new)?;

    // Swap: move the running app aside, put the new one in its place, and roll back on failure.
    // The running process keeps its open executable until the restart.
    let old = stage.path().join("previous.app");
    std::fs::rename(app, &old).map_err(|_| "Can't replace WheelAI in its folder.")?;
    if std::fs::rename(&new, app).is_err() {
        let _ = std::fs::rename(&old, app);
        return Err("Can't replace WheelAI in its folder.");
    }
    Ok(Some(version))
}

/// The update must pass `codesign`. When the installed app is signed with a certificate, the
/// update must also satisfy the installed app's designated requirement, so only builds signed
/// with the same certificate replace it. Ad hoc builds rely on HTTPS and the SHA-256.
#[cfg(target_os = "macos")]
fn verify(app: &Path, new: &Path) -> Result<(), &'static str> {
    const UNSIGNED: &str = "The update isn't signed by WheelAI, so it wasn't installed.";
    tool(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(new),
    )
    .ok_or(UNSIGNED)?;
    let out = Command::new("/usr/bin/codesign")
        .args(["-d", "-r-"])
        .arg(app)
        .output()
        .map_err(|_| UNSIGNED)?;
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let requirement = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("designated => "))
        .map(str::to_string);
    match requirement {
        Some(r) if r.contains("certificate") => {
            let test = format!("={r}");
            tool(
                Command::new("/usr/bin/codesign")
                    .args(["--verify", "-R", &test])
                    .arg(new),
            )
            .ok_or(UNSIGNED)
        }
        _ => Ok(()),
    }
}

/// Downloads `url` over HTTPS (or a local file in tests) into `to`, or returns the body.
#[cfg(target_os = "macos")]
fn fetch(url: &str, to: Option<&Path>) -> Result<Vec<u8>, ()> {
    let mut c = Command::new("/usr/bin/curl");
    c.args(["-fsSL", "--max-time", "300", "--retry", "2"])
        .args(["-H", "Accept: application/vnd.github+json"])
        .args(["-A", concat!("WheelAI/", env!("CARGO_PKG_VERSION"))]);
    if !cfg!(test) {
        c.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    if let Some(to) = to {
        c.arg("-o").arg(to);
    }
    let out = c.arg(url).output().map_err(|_| ())?;
    out.status.success().then_some(out.stdout).ok_or(())
}
#[cfg(target_os = "macos")]
fn sha256(file: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(file)
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status
        .success()
        .then(|| text.split_whitespace().next().map(str::to_ascii_lowercase))?
}
#[cfg(target_os = "macos")]
fn plist(app: &Path, key: &str) -> Option<String> {
    let out = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .ok()?;
    let value = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !value.is_empty()).then_some(value)
}
#[cfg(target_os = "macos")]
fn tool(command: &mut Command) -> Option<()> {
    let status = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?;
    status.success().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse("0.10.0-dev"), Some((0, 10, 0)));
        assert_eq!(parse("1.2"), None);
        assert_eq!(parse("1.2.3.4"), None);
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("v1.0.0", "0.99.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("garbage", "0.1.0"));
    }

    /// Builds a fake signed bundle, publishes it as a local "release" and installs it over an
    /// older one, then checks that a tampered download is refused and the app left alone.
    #[cfg(target_os = "macos")]
    #[test]
    fn installs_and_refuses_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let make = |at: &Path, version: &str| {
            std::fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
            std::fs::write(at.join("Contents/MacOS/wheelai"), version).unwrap();
            let plist = format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>app.WheelAI.Test</string>\
                 <key>CFBundleExecutable</key><string>wheelai</string>\
                 <key>CFBundleShortVersionString</key><string>{version}</string>\
                 </dict></plist>"
            );
            std::fs::write(at.join("Contents/Info.plist"), plist).unwrap();
            tool(
                Command::new("/usr/bin/codesign")
                    .args(["--force", "-s", "-"])
                    .arg(at),
            )
            .unwrap();
        };
        let installed = root.join("Apps/WheelAI.app");
        make(&installed, "0.1.0");
        let build = root.join("build/WheelAI.app");
        make(&build, "0.2.0");
        let download = root.join("download");
        std::fs::create_dir_all(&download).unwrap();
        let zip = download.join("WheelAI-0.2.0-macos.zip");
        tool(
            Command::new("/usr/bin/ditto")
                .args(["-c", "-k", "--keepParent"])
                .arg(&build)
                .arg(&zip),
        )
        .unwrap();
        let prefix = format!("file://{}/", download.display());
        let publish = |sum: &str| {
            std::fs::write(
                download.join("WheelAI-0.2.0-macos.zip.sha256"),
                format!("{sum}  WheelAI-0.2.0-macos.zip\n"),
            )
            .unwrap();
            let feed = serde_json::json!({
                "tag_name": "v0.2.0",
                "assets": [
                    {"name": "WheelAI-0.2.0-macos.zip", "browser_download_url": format!("{prefix}WheelAI-0.2.0-macos.zip")},
                    {"name": "WheelAI-0.2.0-macos.zip.sha256", "browser_download_url": format!("{prefix}WheelAI-0.2.0-macos.zip.sha256")},
                ]
            });
            std::fs::write(download.join("latest.json"), feed.to_string()).unwrap();
            format!("{prefix}latest.json")
        };
        let read = || std::fs::read_to_string(installed.join("Contents/MacOS/wheelai")).unwrap();

        let feed = publish(&"0".repeat(64));
        assert_eq!(
            install(&feed, &prefix, &installed, "0.1.0"),
            Err("The update was damaged in transit, so it wasn't installed.")
        );
        assert_eq!(read(), "0.1.0");
        let feed = publish(&sha256(&zip).unwrap());
        assert_eq!(
            install(&feed, "https://github.com/", &installed, "0.1.0"),
            Err("The latest release has no macOS download yet.")
        );
        assert_eq!(install(&feed, &prefix, &installed, "0.2.0"), Ok(None));
        assert_eq!(
            install(&feed, &prefix, &installed, "0.1.0"),
            Ok(Some("0.2.0".into()))
        );
        assert_eq!(read(), "0.2.0");
        // Nothing is left beside the app.
        let left: Vec<_> = std::fs::read_dir(root.join("Apps")).unwrap().collect();
        assert_eq!(left.len(), 1);
    }
}
