//! Automatic updates from GitHub Releases. A release build checks the latest release, downloads
//! the macOS zip, verifies its SHA-256, bundle ID, version and code signature, swaps it in place
//! of the installed app and asks for a restart. Windows stages and verifies its zip the same way
//! and installs it on restart or quit (`update/win.rs`). Development builds only show their
//! version. Every step fails closed: anything unexpected leaves the installed app alone.
use super::*;
use crate::workflow::Stage;
use std::sync::atomic::Ordering;
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
mod progress;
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
    /// Asking GitHub for the latest release.
    Checking,
    /// Fetching this newer version, and the percentage so far when its size is known.
    Downloading(String, Option<u8>),
    /// Verifying this version and putting it in place.
    Installing(String),
    Current,
    /// The newer version is installed; it runs after a restart.
    Ready(String),
    Failed(&'static str),
    /// A development build or a system without updates yet.
    Unsupported,
}

impl Update {
    /// Whether a check, or the update it found, is under way.
    pub fn working(&self) -> bool {
        matches!(
            self,
            Update::Checking | Update::Downloading(..) | Update::Installing(_)
        )
    }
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
        if self.update.working() {
            // Asking again from the menu also brings back progress that was hidden.
            if ask >= self.update_ask {
                self.update_ask = ask;
                self.answer_update()
            }
            return;
        }
        self.update_ask = ask;
        if !supported() {
            self.update = Update::Unsupported;
            self.answer_update();
            return;
        }
        if matches!(self.update, Update::Ready(_)) {
            self.answer_update();
            return;
        }
        self.update = Update::Checking;
        self.update_menu();
        self.answer_update();
        let h = self.handle();
        std::thread::spawn(move || {
            let result = run(&|step| {
                h.update(move |s, tx| {
                    tx.animated();
                    s.update_step(step)
                })
            });
            h.update(move |s, tx| {
                tx.animated();
                let asked = s.update_ask > Ask::Timer;
                let step = match result {
                    Ok(Some(v)) => {
                        s.status = ready_words(&v);
                        Update::Ready(v)
                    }
                    Ok(None) => {
                        if asked {
                            s.status = "WheelAI is up to date".into()
                        }
                        Update::Current
                    }
                    Err(e) => {
                        if asked {
                            s.status = e.into()
                        }
                        Update::Failed(e)
                    }
                };
                s.update_step(step)
            });
        });
    }
    /// Moves the update on. A new percentage only changes the words already showing.
    pub(crate) fn update_step(&mut self, step: Update) {
        let same = std::mem::discriminant(&step) == std::mem::discriminant(&self.update);
        self.update = step;
        if let Some(words) = &self.update_words {
            words.set(self.update_note());
        }
        if !same {
            self.update_menu();
            self.update_due = true;
            self.say_update()
        }
    }
    /// Answers someone who just asked, over whatever message is up, though never over an action.
    fn answer_update(&mut self) {
        self.update_due = true;
        self.update_hidden = false;
        if self.update_ask != Ask::Menu {
            return;
        }
        if matches!(self.stage, Stage::Note | Stage::Fix | Stage::Floating) {
            self.stage = Stage::Hidden
        }
        self.say_update()
    }
    /// Says where a check asked for from the menu stands, in Orbit's message. It waits for an
    /// action, its result, the wheel or another message to go first; `tick` tries again. Progress
    /// also gives way to the floating button, and comes back after it.
    pub(crate) fn say_update(&mut self) {
        if self.update_ask != Ask::Menu {
            return;
        }
        if self.update.working() {
            let showing = self.stage == Stage::Updating;
            if self.update_hidden || !(showing && self.update_due || self.stage == Stage::Hidden) {
                return;
            }
            // Progress takes the floating button's place for this selection.
            self.suppressed |= self.floating_visible;
            self.floating_visible = false;
            self.update_due = false;
            let words = rune::LiveText::new(self.update_note());
            self.update_words = Some(words.clone());
            self.display(crate::panel::Mode::Updating(words));
            return;
        }
        let free = matches!(
            self.stage,
            Stage::Hidden | Stage::Floating | Stage::Updating
        );
        if !self.update_due || !free {
            return;
        }
        self.update_due = false;
        self.update_words = None;
        let words = match &self.update {
            Update::Current => "WheelAI is up to date".into(),
            Update::Ready(v) => ready_words(v),
            _ => self.update_note(),
        };
        self.message(&words)
    }
    /// Puts the progress away. How the update went still shows.
    pub fn hide_update(&mut self) {
        self.update_hidden = true;
        self.hide()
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
    /// What the Settings page says about updates, and the progress in Orbit's message.
    pub fn update_note(&self) -> String {
        match &self.update {
            Update::Unsupported if !RELEASED => {
                "A development build. Releases from GitHub update themselves.".into()
            }
            Update::Unsupported => "Automatic updates aren't available on this system yet.".into(),
            Update::Checking => "Checking for updates…".into(),
            Update::Downloading(v, Some(n)) => format!("Downloading WheelAI {v}… {n}%"),
            Update::Downloading(v, None) => format!("Downloading WheelAI {v}…"),
            Update::Installing(v) => format!("Installing WheelAI {v}…"),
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
/// Raised as WheelAI quits: a download stops, and an update not in place yet is given up.
static QUITTING: AtomicBool = AtomicBool::new(false);
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
fn quitting() -> bool {
    QUITTING.load(Ordering::Acquire)
}
/// Held while an update's hidden folder is beside the app.
#[cfg(target_os = "macos")]
static STAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(target_os = "macos")]
const STAGED: &str = ".WheelAI-update-";
/// Stops an update as WheelAI quits, and waits up to two seconds for its folder to go. Past
/// that, the next launch clears it (`tidy`).
pub fn stop() {
    QUITTING.store(true, Ordering::Release);
    #[cfg(target_os = "macos")]
    for _ in 0..200 {
        if !matches!(STAGE.try_lock(), Err(std::sync::TryLockError::WouldBlock)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10))
    }
}
/// Deletes the hidden folders updates left in `folder` when WheelAI was ended partway.
#[cfg(target_os = "macos")]
fn sweep(folder: &Path) {
    let Ok(_free) = STAGE.try_lock() else { return };
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        // A link isn't a folder here, so nothing outside is ever touched.
        if entry.file_name().to_string_lossy().starts_with(STAGED)
            && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
/// Clears an update staged by an earlier run of WheelAI.
pub fn tidy() {
    #[cfg(target_os = "macos")]
    if supported()
        && let Some(folder) = bundle().as_deref().and_then(Path::parent)
    {
        sweep(folder)
    }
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
fn run(tell: &dyn Fn(Update)) -> Result<Option<String>, &'static str> {
    win::run(tell)
}
#[cfg(not(any(target_os = "macos", windows)))]
fn run(_: &dyn Fn(Update)) -> Result<Option<String>, &'static str> {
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
fn run(tell: &dyn Fn(Update)) -> Result<Option<String>, &'static str> {
    let app = bundle().ok_or("WheelAI isn't running from an installed app")?;
    let feed = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    install(&feed, &prefix, &app, VERSION, tell)
}

/// Fetches `feed` (a GitHub release as JSON) and, when it is newer than `current`, installs its
/// macOS zip over `app`, telling `tell` as it downloads and installs. Downloads must start with
/// `prefix`. Returns the installed version.
#[cfg(target_os = "macos")]
fn install(
    feed: &str,
    prefix: &str,
    app: &Path,
    current: &str,
    tell: &dyn Fn(Update),
) -> Result<Option<String>, &'static str> {
    const OFFLINE: &str = "Couldn't reach GitHub to check for updates.";
    let release: serde_json::Value = serde_json::from_slice(&fetch(feed).map_err(|_| OFFLINE)?)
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
        let assets = release["assets"].as_array()?;
        let asset = assets.iter().find(|a| a["name"] == name)?;
        let url = asset["browser_download_url"].as_str()?;
        url.starts_with(prefix)
            .then(|| (url.to_string(), asset["size"].as_u64()))
    };
    const MISSING: &str = "The latest release has no macOS download yet.";
    let (zip_url, size) = asset(&zip_name).ok_or(MISSING)?;
    let (sum_url, _) = asset(&format!("{zip_name}.sha256")).ok_or(MISSING)?;
    let signer = signer(app)?;
    const DOWNLOAD: &str = "The update didn't download. WheelAI will try again later.";
    let sums = fetch(&sum_url).map_err(|_| DOWNLOAD)?;

    // Declared before the folder, so it's let go of only once the folder is gone.
    let _staged = STAGE.lock().map_err(|_| DOWNLOAD)?;
    // Stage beside the app so the final swap is a rename on one volume.
    let parent = app.parent().ok_or("WheelAI isn't installed in a folder")?;
    let stage = tempfile::Builder::new()
        .prefix(STAGED)
        .tempdir_in(parent)
        .map_err(|_| "Can't write to the folder WheelAI is installed in.")?;
    let zip = stage.path().join(&zip_name);
    progress::watch(
        curl(&zip_url, progress::PATIENT).arg("-o").arg(&zip),
        &zip,
        size,
        &|percent| tell(Update::Downloading(version.clone(), percent)),
        &quitting,
    )
    .map_err(|_| DOWNLOAD)?;
    tell(Update::Installing(version.clone()));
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
    verify(&new, signer.as_deref())?;

    // Swap: move the running app aside, put the new one in its place, and roll back on failure.
    // The running process keeps its open executable until the restart.
    if quitting() {
        return Err(DOWNLOAD);
    }
    let old = stage.path().join("previous.app");
    std::fs::rename(app, &old).map_err(|_| "Can't replace WheelAI in its folder.")?;
    if std::fs::rename(&new, app).is_err() {
        let _ = std::fs::rename(&old, app);
        return Err("Can't replace WheelAI in its folder.");
    }
    Ok(Some(version))
}

/// The signing rule of the installed app that updates must meet, or `None` for an ad hoc build,
/// which has no certificate and relies on HTTPS and the SHA-256. A signature that can't be read
/// stops the update: it can't be told which of the two it is.
#[cfg(target_os = "macos")]
fn signer(app: &Path) -> Result<Option<String>, &'static str> {
    const UNREADABLE: &str = "WheelAI couldn't read its own signature, so it didn't update. Reinstall WheelAI to get updates again.";
    let out = Command::new("/usr/bin/codesign")
        .args(["-d", "-r-"])
        .arg(app)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .ok_or(UNREADABLE)?;
    let text = String::from_utf8_lossy(&out.stdout);
    // `codesign` puts "# " before a rule it worked out itself, as for an ad hoc build.
    let rule = text
        .lines()
        .find_map(|l| l.trim_start_matches("# ").strip_prefix("designated => "));
    match rule {
        Some(r) if r.contains("certificate") => Ok(Some(r.into())),
        Some(r) if r.starts_with("cdhash ") => Ok(None),
        _ => Err(UNREADABLE),
    }
}
/// The update must pass `codesign` and, when the installed app is signed with a certificate,
/// meet its rule (`signer`), so only builds signed with the same certificate replace it.
#[cfg(target_os = "macos")]
fn verify(new: &Path, signer: Option<&str>) -> Result<(), &'static str> {
    const UNSIGNED: &str = "The update isn't signed by WheelAI, so it wasn't installed.";
    let check =
        |args: &[&str]| tool(Command::new("/usr/bin/codesign").args(args).arg(new)).ok_or(UNSIGNED);
    check(&["--verify", "--deep", "--strict"])?;
    match signer {
        Some(rule) => check(&["--verify", "-R", &format!("={rule}")]),
        None => Ok(()),
    }
}

/// `curl` for `url`, over HTTPS (or a local file in tests), within `limits`.
#[cfg(target_os = "macos")]
fn curl(url: &str, limits: &[&str]) -> Command {
    let mut c = Command::new("/usr/bin/curl");
    c.args(["-fsSL", "--retry", "2"])
        .args(limits)
        .args(["-H", "Accept: application/vnd.github+json"])
        .args(["-A", concat!("WheelAI/", env!("CARGO_PKG_VERSION"))]);
    if !cfg!(test) {
        c.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    c.arg(url);
    c
}
/// The body of a small reply.
#[cfg(target_os = "macos")]
fn fetch(url: &str) -> Result<Vec<u8>, ()> {
    let out = curl(url, progress::BRIEF).output().map_err(|_| ())?;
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

        // What each try said it was doing, without the percentages, which depend on timing.
        let said = std::cell::RefCell::new(vec![]);
        let install = |feed: &str, prefix: &str, app: &Path, current: &str| {
            said.borrow_mut().clear();
            install(feed, prefix, app, current, &|step| {
                let step = match step {
                    Update::Downloading(v, _) => format!("download {v}"),
                    Update::Installing(v) => format!("install {v}"),
                    other => panic!("{other:?}"),
                };
                let mut said = said.borrow_mut();
                if said.last() != Some(&step) {
                    said.push(step)
                }
            })
        };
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
        assert!(said.borrow().is_empty());
        assert_eq!(install(&feed, &prefix, &installed, "0.2.0"), Ok(None));
        assert!(said.borrow().is_empty());
        assert_eq!(
            install(&feed, &prefix, &installed, "0.1.0"),
            Ok(Some("0.2.0".into()))
        );
        assert_eq!(*said.borrow(), ["download 0.2.0", "install 0.2.0"]);
        assert_eq!(read(), "0.2.0");
        // As WheelAI quits, an update gives up before it's in place.
        QUITTING.store(true, Ordering::Release);
        let given_up = install(&feed, &prefix, &installed, "0.1.0");
        QUITTING.store(false, Ordering::Release);
        assert_eq!(
            given_up,
            Err("The update didn't download. WheelAI will try again later.")
        );
        assert_eq!(read(), "0.2.0");
        // An installed app whose signature can't be read stops before anything is downloaded.
        let sealed = installed.join("Contents/_CodeSignature");
        std::fs::rename(&sealed, root.join("aside")).unwrap();
        std::fs::write(installed.join("Contents/MacOS/wheelai"), "0.2.0").unwrap();
        let unread = install(&feed, &prefix, &installed, "0.1.0").unwrap_err();
        assert!(unread.starts_with("WheelAI couldn't read its own signature"));
        assert!(said.borrow().is_empty());
        // Nothing is left beside the app.
        let left: Vec<_> = std::fs::read_dir(root.join("Apps")).unwrap().collect();
        assert_eq!(left.len(), 1);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn folders_left_by_an_update_are_cleared_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        for name in [".WheelAI-update-a1/unpacked", "WheelAI.app", "Kept/file"] {
            std::fs::create_dir_all(at(name)).unwrap()
        }
        std::os::unix::fs::symlink(at("Kept"), at(".WheelAI-update-link")).unwrap();
        // Another test's update may hold the folder for a moment.
        for _ in 0..100 {
            sweep(dir.path());
            if !at(".WheelAI-update-a1").exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100))
        }
        assert!(!at(".WheelAI-update-a1").exists());
        assert!(at("WheelAI.app").exists() && at("Kept/file").exists());
        assert!(at(".WheelAI-update-link").is_symlink());
    }

    /// Downloads the latest release for real and installs it over a stand-in in a temporary
    /// folder, printing its progress.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "Downloads the latest release from GitHub"]
    fn installs_the_latest_release() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("WheelAI.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
             <key>CFBundleIdentifier</key><string>app.WheelAI.WheelAI</string>\
             <key>CFBundleExecutable</key><string>wheelai</string></dict></plist>",
        )
        .unwrap();
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/wheelai")).unwrap();
        let mut sign = Command::new("/usr/bin/codesign");
        tool(sign.args(["--force", "-s", "-"]).arg(&app)).unwrap();
        let feed = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let prefix = format!("https://github.com/{REPO}/releases/download/");
        let start = std::time::Instant::now();
        let version = install(&feed, &prefix, &app, "0.0.1", &|step| {
            eprintln!("{:?} {step:?}", start.elapsed())
        })
        .unwrap()
        .unwrap();
        assert_eq!(plist(&app, "CFBundleShortVersionString"), Some(version));
    }
}
