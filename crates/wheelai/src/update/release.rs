//! What both systems' updates share: reading the latest release from GitHub, downloading its zip
//! and checking its SHA-256. Unpacking, checking the signature and putting the new version in
//! place differ, and stay with each system.
use super::{REPO, Update, progress};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const DOWNLOAD: &str = "The update didn't download. WheelAI will try again later.";
pub const DAMAGED: &str = "The update was damaged in transit, so it wasn't installed.";
pub const FOREIGN: &str = "The update isn't a WheelAI build, so it wasn't installed.";
pub const UNSIGNED: &str = "The update isn't signed by WheelAI, so it wasn't installed.";
pub const FOLDER: &str = "Can't write to the folder WheelAI is installed in.";
#[cfg(not(windows))]
const MISSING: &str = "The latest release has no macOS download yet.";
#[cfg(windows)]
const MISSING: &str = "The latest release has no Windows download yet.";

/// Where releases are listed, and how the address of each download must start.
pub struct Source {
    pub feed: String,
    pub prefix: String,
}
impl Source {
    /// WheelAI's own releases on GitHub.
    pub fn github() -> Self {
        Self {
            feed: format!("https://api.github.com/repos/{REPO}/releases/latest"),
            prefix: format!("https://github.com/{REPO}/releases/download/"),
        }
    }
}
/// A release newer than the one running, with its zip for this system.
pub struct Release {
    pub version: String,
    name: String,
    zip: String,
    size: Option<u64>,
    sum: String,
}
impl Release {
    /// The latest release (GitHub's JSON) when it is newer than `current`. Its zip is named for
    /// `system`, such as `macos` or `windows-x64`.
    pub fn newer_than(
        current: &str,
        from: &Source,
        system: &str,
    ) -> Result<Option<Self>, &'static str> {
        const STRANGE: &str = "GitHub sent an unexpected reply.";
        let feed = fetch(&from.feed).map_err(|_| "Couldn't reach GitHub to check for updates.")?;
        let release: serde_json::Value = serde_json::from_slice(&feed).map_err(|_| STRANGE)?;
        let tag = release["tag_name"].as_str().unwrap_or_default();
        let version = tag.trim_start_matches('v').to_string();
        if parse(&version).is_none() {
            return Err(STRANGE);
        }
        if !newer(&version, current) {
            return Ok(None);
        }
        let asset = |name: &str| {
            let assets = release["assets"].as_array()?;
            let asset = assets.iter().find(|a| a["name"] == name)?;
            let url = asset["browser_download_url"].as_str()?;
            url.starts_with(&from.prefix)
                .then(|| (url.to_string(), asset["size"].as_u64()))
        };
        let name = format!("WheelAI-{version}-{system}.zip");
        let (zip, size) = asset(&name).ok_or(MISSING)?;
        let (sum, _) = asset(&format!("{name}.sha256")).ok_or(MISSING)?;
        Ok(Some(Self {
            version,
            name,
            zip,
            size,
            sum,
        }))
    }
    /// Downloads the zip into `folder`, telling `tell` how far it is.
    pub fn download(&self, folder: &Path, tell: &dyn Fn(Update)) -> Result<PathBuf, &'static str> {
        let zip = folder.join(&self.name);
        progress::watch(
            curl(&self.zip, progress::PATIENT).arg("-o").arg(&zip),
            &zip,
            self.size,
            &|percent| tell(Update::Downloading(self.version.clone(), percent)),
            &super::quitting,
        )
        .map_err(|_| DOWNLOAD)?;
        Ok(zip)
    }
    /// The SHA-256 the release gives for its zip.
    pub fn sum(&self) -> Result<String, &'static str> {
        let sums = fetch(&self.sum).map_err(|_| DOWNLOAD)?;
        Ok(String::from_utf8_lossy(&sums)
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase())
    }
}
/// Refuses a zip whose SHA-256 isn't `sum`, or a `sum` that isn't one.
pub fn intact(zip: &Path, sum: &str) -> Result<(), &'static str> {
    let whole = sum.len() == 64 && sha256(zip).is_some_and(|s| s == sum);
    whole.then_some(()).ok_or(DAMAGED)
}

/// `1.2.3` from `v1.2.3` or `1.2.3-beta`, for comparing versions.
pub fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut parts = v.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}
fn newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

/// `curl` for `url`, over HTTPS (or a local file in tests), within `limits`, with no console.
fn curl(url: &str, limits: &[&str]) -> Command {
    #[cfg(not(windows))]
    let mut c = Command::new("/usr/bin/curl");
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut c = Command::new(Path::new(&root).join(r"System32\curl.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    };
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
fn fetch(url: &str) -> Result<Vec<u8>, ()> {
    let out = curl(url, progress::BRIEF).output().map_err(|_| ())?;
    out.status.success().then_some(out.stdout).ok_or(())
}
#[cfg(not(windows))]
pub fn sha256(file: &Path) -> Option<String> {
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
#[cfg(windows)]
pub fn sha256(file: &Path) -> Option<String> {
    let mut f = std::fs::File::open(file).ok()?;
    let mut buf = Box::new([0u8; 64 * 1024]);
    let hash = rune_update::win_install::file_sha256(&mut f, &mut buf).ok()?;
    Some(hash.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        // Each part is a number: 10 comes after 9.
        assert!(newer("2.0.10", "2.0.9") && !newer("2.0.9", "2.0.10"));
        assert!(newer("10.0.0", "9.9.9"));
        // An older or equal release never replaces this one, whatever is after its number.
        assert!(!newer("1.9.9", "2.0.0") && !newer("2.0.0-beta", "2.0.0"));
        for bad in [
            "",
            "v",
            "1..3",
            "1.2.x",
            "1.2.-3",
            "1.2.99999999999999999999",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
    /// The number CI gives a release, from the commits since the last one.
    #[cfg(target_os = "macos")]
    #[test]
    fn commits_decide_the_next_release_number() {
        let next = |last: Option<&str>, commits: &[&str]| {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let git = |args: &[&str]| {
                let mut c = Command::new("/usr/bin/git");
                for set in [
                    "user.name=Test",
                    "user.email=test@example.invalid",
                    "commit.gpgsign=false",
                    "tag.gpgsign=false",
                    "core.hooksPath=/dev/null",
                ] {
                    c.args(["-c", set]);
                }
                let done = c.current_dir(root).args(args).output().unwrap();
                assert!(done.status.success(), "{args:?}");
            };
            let commit = |m: &str| git(&["commit", "-q", "--allow-empty", "-m", m]);
            std::fs::create_dir(root.join("scripts")).unwrap();
            let script = root.join("scripts/next-version.sh");
            std::fs::write(&script, include_str!("../../../../scripts/next-version.sh")).unwrap();
            std::fs::write(root.join("Cargo.toml"), "version = \"0.1.0\"\n").unwrap();
            git(&["init", "-q"]);
            commit("feat: start");
            if let Some(tag) = last {
                git(&["tag", tag])
            }
            commits.iter().for_each(|m| commit(m));
            let out = Command::new("/bin/bash").arg(&script).output().unwrap();
            let said = String::from_utf8(out.stdout).unwrap().trim().to_string();
            out.status.success().then_some(said)
        };
        let is = |v: &str| Some(v.to_string());
        assert_eq!(next(None, &[]), is("0.1.0"));
        // Nothing new, no release.
        assert_eq!(next(Some("v1.4.2"), &[]), is(""));
        assert_eq!(next(Some("v1.4.2"), &["fix: a", "docs: b"]), is("1.4.3"));
        assert_eq!(
            next(Some("v1.4.2"), &["fix: a", "feat(ui): b"]),
            is("1.5.0")
        );
        assert_eq!(
            next(Some("v1.4.2"), &["feat: a", "fix(ai)!: b"]),
            is("2.0.0")
        );
        let breaking = "feat: a\n\nBREAKING CHANGE: b";
        assert_eq!(next(Some("v1.4.2"), &[breaking]), is("2.0.0"));
        assert_eq!(next(Some("v0.4.2"), &["feat!: a"]), is("0.5.0"));
        // A number asked for by name, but never an older one.
        let asks = |v: &str| format!("feat: a\n\nRelease-As: {v}");
        assert_eq!(next(Some("v0.9.9"), &[&asks("1.0.0")]), is("1.0.0"));
        assert_eq!(next(Some("v1.4.2"), &[&asks("1.4.2")]), None);
    }
    /// A made-up release in a folder: only a newer one, with both files at the expected address,
    /// is offered, and only the zip its checksum names is let through.
    #[test]
    fn only_a_newer_whole_release_is_offered() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let slash = if cfg!(windows) { "/" } else { "" };
        let prefix = format!("file://{slash}{}/", dir.path().display()).replace('\\', "/");
        let source = Source {
            feed: format!("{prefix}latest.json"),
            prefix: prefix.clone(),
        };
        let ask = |current: &str| Release::newer_than(current, &source, "test");
        let offline = "Couldn't reach GitHub to check for updates.";
        assert_eq!(ask("0.1.0").err(), Some(offline));
        let publish = |feed: String| std::fs::write(at("latest.json"), feed).unwrap();
        for strange in ["<html>", "{}", r#"{"tag_name": "nightly"}"#] {
            publish(strange.into());
            assert_eq!(ask("0.1.0").err(), Some("GitHub sent an unexpected reply."));
        }
        let zip = "WheelAI-0.2.0-test.zip";
        let file = |name: &str, from: &str| json!({"name": name, "size": 3, "browser_download_url": format!("{from}{name}")});
        let sums = format!("{zip}.sha256");
        for files in [
            vec![],
            vec![file(zip, &prefix)],
            vec![file(zip, "https://example.com/"), file(&sums, &prefix)],
            vec![file(zip, &prefix), file(&sums, "https://example.com/")],
        ] {
            publish(json!({"tag_name": "v0.2.0", "assets": files}).to_string());
            assert_eq!(ask("0.1.0").err(), Some(MISSING));
            assert!(ask("0.2.0").unwrap().is_none());
        }
        let files = [file(zip, &prefix), file(&sums, &prefix)];
        publish(json!({"tag_name": "v0.2.0", "assets": files}).to_string());
        let release = ask("0.1.0").unwrap().unwrap();
        assert_eq!((&*release.version, release.size), ("0.2.0", Some(3)));
        // Nothing to download, then the zip and its checksum.
        let into = at("into");
        std::fs::create_dir(&into).unwrap();
        assert_eq!(release.download(&into, &|_| {}), Err(DOWNLOAD));
        assert_eq!(release.sum(), Err(DOWNLOAD));
        std::fs::write(at(zip), "zip").unwrap();
        let sum = sha256(&at(zip)).unwrap();
        std::fs::write(at(&sums), format!("{}  {zip}\n", sum.to_uppercase())).unwrap();
        let got = release.download(&into, &|_| {}).unwrap();
        assert_eq!(got, into.join(zip));
        assert_eq!(release.sum().as_deref(), Ok(&*sum));
        assert_eq!(intact(&got, &sum), Ok(()));
        for wrong in ["", &sum[1..], &"0".repeat(64)] {
            assert_eq!(intact(&got, wrong), Err(DAMAGED));
        }
        std::fs::write(&got, "zap").unwrap();
        assert_eq!(intact(&got, &sum), Err(DAMAGED));
    }
}
