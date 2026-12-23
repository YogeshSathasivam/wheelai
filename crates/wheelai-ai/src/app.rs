//! Finding an AI's app on disk, checking that it's its maker's own build and remembering that,
//! until the file changes: these apps update themselves while WheelAI is open, into a new folder
//! or over the old file.
use crate::{Check, Fault, Session, Why, scratch};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

/// An AI's app: where its maker's installer and the package managers put it, who signs it, and
/// what to say when it isn't there or isn't theirs.
pub(crate) struct App {
    /// Each in the user's own folder (`~/` on macOS, `%LOCALAPPDATA%\` on Windows), in
    /// `%ProgramFiles%\`, or a full path. The first that holds an app is the one used.
    pub places: &'static [&'static str],
    pub maker: Maker,
    pub missing: Fault,
    pub unsigned: Fault,
}
/// Who signs an app. Each system reads its own part.
#[allow(dead_code)]
pub(crate) struct Maker {
    /// The Apple Developer ID team.
    pub team: &'static str,
    /// The code-signing identifier, for a maker that sets a fixed one.
    pub identifier: Option<&'static str>,
    /// The name on the Windows certificate.
    pub publisher: &'static str,
}
impl App {
    fn builds(&self) -> impl Iterator<Item = Build> {
        self.places.iter().filter_map(|p| Build::at(&whole(p)?))
    }
    /// The app on this computer, not checked yet.
    pub fn find(&self) -> Check<Build> {
        self.builds().next().ok_or(self.missing)
    }
    /// The first of the places that holds the maker's own build. Another program of the same
    /// name is passed over.
    #[cfg(target_os = "macos")]
    pub fn find_genuine(&self) -> Check<PathBuf> {
        let mut found = self.builds().peekable();
        found.peek().ok_or(self.missing)?;
        found
            .find(|b| self.genuine(&b.path).is_ok())
            .map(|b| b.path)
            .ok_or(self.unsigned)
    }
    /// Checks that a build is the maker's own.
    pub fn genuine(&self, path: &Path) -> Check<()> {
        self.maker.made(path)?.then_some(()).ok_or(self.unsigned)
    }
    /// Checks that a build is the maker's own and of the release `line` this was tested with, by
    /// what `version` prints in the empty folder it's given.
    pub fn tested(
        &self,
        path: &Path,
        (line, untested): (&str, Fault),
        version: impl FnOnce(&Path) -> Check<(bool, Vec<u8>)>,
    ) -> Check<PathBuf> {
        self.genuine(path)?;
        let dir = scratch()?;
        let (_, printed) = version(dir.path())?;
        if !printed.starts_with(line.as_bytes()) {
            return Err(untested);
        }
        Ok(path.into())
    }
}
/// Runs an app's own sign-in, which opens the browser and waits for the user to finish there.
pub(crate) fn sign_in(session: Session, args: &[&str], unfinished: Fault) -> Check<()> {
    let dir = scratch()?;
    let (ok, _) = session.signing_in().invoke(dir.path(), args, "")?;
    ok.then_some(()).ok_or(unfinished)
}
/// A place in full, or `None` when this computer doesn't have that folder.
fn whole(place: &str) -> Option<PathBuf> {
    for (short, folder) in [
        ("~/", "HOME"),
        (r"%LOCALAPPDATA%\", "LOCALAPPDATA"),
        (r"%ProgramFiles%\", "ProgramFiles"),
    ] {
        if let Some(rest) = place.strip_prefix(short) {
            return Some(PathBuf::from(std::env::var_os(folder)?).join(rest));
        }
    }
    Some(place.into())
}
static REFUSALS: Refusals = Refusals::new();
impl Maker {
    /// Whether an executable's signature is whole and this maker's: with its Developer ID on
    /// macOS, by its publisher name on Windows.
    #[cfg(target_os = "macos")]
    fn made(&self, path: &Path) -> Check<bool> {
        let team = self.team;
        let requirement = match self.identifier {
            Some(id) => format!(
                "anchor apple generic and certificate leaf[subject.OU] = \"{team}\" and identifier \"{id}\""
            ),
            // With no identifier to go by, it must be a Developer ID certificate: the requirement
            // Anthropic's own install script checks for `ant`.
            None => format!(
                "anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{team}\""
            ),
        };
        REFUSALS.made_by(path, &requirement, || {
            let status = std::process::Command::new("/usr/bin/codesign")
                .args(["--verify", "--strict"])
                .arg(format!("-R={requirement}"))
                .arg(path)
                .stderr(std::process::Stdio::null())
                .status();
            // Stopped or never started: that says nothing about the app.
            let code = status.ok().and_then(|s| s.code());
            code.map(|c| c == 0)
                .ok_or(Why::Unsigned.say("The app's signature verification failed"))
        })
    }
    #[cfg(windows)]
    fn made(&self, path: &Path) -> Check<bool> {
        REFUSALS.made_by(path, self.publisher, || {
            crate::win::signed(path, self.publisher)
        })
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    fn made(&self, _: &Path) -> Check<bool> {
        Err(Why::Broken.say("Provider blocked pending native signature verification"))
    }
}

/// One build of an app: where it really is, and what tells it apart from the next one there.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Build {
    pub path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
}
impl Build {
    /// The build at `place`, with links followed.
    pub fn at(place: &Path) -> Option<Build> {
        let path = place.canonicalize().ok()?;
        let meta = path.metadata().ok()?;
        Some(Build {
            size: meta.len(),
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            path,
        })
    }
}
/// What checking an app found, kept for as long as the same build is there. A failure isn't kept.
pub(crate) struct Checked<T>(Mutex<Option<(Build, Arc<T>)>>);
impl<T> Checked<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }
    /// What `check` found for `build`: from memory, or by checking it now when it's new.
    pub fn get(&self, build: Build, check: impl FnOnce(&Path) -> Check<T>) -> Check<Arc<T>> {
        let kept = || {
            self.0
                .lock()
                .map_err(|_| Why::Broken.say("Provider unavailable"))
        };
        if let Some((known, found)) = kept()?.as_ref()
            && *known == build
        {
            return Ok(found.clone());
        }
        // Not held while checking, which starts the app and may take seconds.
        let found = Arc::new(check(&build.path)?);
        *kept()? = Some((build, found.clone()));
        Ok(found)
    }
}
/// How long a refused build is believed to be still the wrong one. An unchanged file can come good
/// by itself, as when the computer's clock was wrong.
const REFUSED: Duration = Duration::from_secs(600);
/// Builds that aren't by the maker they were checked for. A missing or refused app is looked for
/// every few seconds, and checking a signature reads the whole file.
pub(crate) struct Refusals(Mutex<Vec<(Build, String, Instant)>>);
impl Refusals {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }
    /// Whether the build at `path` is by `maker`. Only a no is remembered, and only until the
    /// file changes; a check that couldn't be made isn't.
    pub fn made_by(
        &self,
        path: &Path,
        maker: &str,
        check: impl FnOnce() -> Check<bool>,
    ) -> Check<bool> {
        let Some(build) = Build::at(path) else {
            return check();
        };
        if let Ok(mut known) = self.0.lock() {
            known.retain(|(_, _, at)| at.elapsed() < REFUSED);
            if known.iter().any(|(b, m, _)| *b == build && m == maker) {
                return Ok(false);
            }
        }
        let ok = check()?;
        if !ok && let Ok(mut known) = self.0.lock() {
            known.push((build, maker.into(), Instant::now()))
        }
        Ok(ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_refused_app_is_checked_again_only_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        fs::write(&app, "one").unwrap();
        let (refused, checks) = (Refusals::new(), Cell::new(0));
        let ask = |maker: &str, answer: Check<bool>| {
            refused.made_by(&app, maker, || {
                checks.set(checks.get() + 1);
                answer
            })
        };
        // Not being able to check says nothing about the app.
        assert_eq!(ask("OpenAI", Err("offline".into())), Err("offline".into()));
        assert_eq!(ask("OpenAI", Ok(false)), Ok(false));
        assert_eq!(ask("OpenAI", Ok(true)), Ok(false));
        assert_eq!(checks.get(), 2);
        // The same file may still be another maker's, and a pass is never remembered here.
        assert_eq!(ask("GitHub", Ok(true)), Ok(true));
        assert_eq!(ask("GitHub", Ok(false)), Ok(false));
        assert_eq!(checks.get(), 4);
        fs::write(&app, "two, longer").unwrap();
        assert_eq!(ask("OpenAI", Ok(true)), Ok(true));
        assert_eq!(checks.get(), 5);
    }
    use std::{cell::Cell, fs};
    #[test]
    fn an_app_is_checked_again_only_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        assert_eq!(Build::at(&app), None);
        fs::write(&app, "one").unwrap();
        let (kept, checks) = (Checked::new(), Cell::new(0));
        let get = |ok: bool| {
            kept.get(Build::at(&app).unwrap(), |path| {
                checks.set(checks.get() + 1);
                ok.then(|| fs::read_to_string(path).unwrap())
                    .ok_or("bad".into())
            })
        };
        assert_eq!(*get(true).unwrap(), "one");
        assert_eq!(*get(true).unwrap(), "one");
        assert_eq!(checks.get(), 1);
        // Updated in place: a build that fails its check never runs on the old one's pass.
        fs::write(&app, "two, longer").unwrap();
        assert_eq!(get(false).err(), Some("bad".into()));
        assert_eq!(*get(true).unwrap(), "two, longer");
        assert_eq!(checks.get(), 3);
    }
    /// Homebrew keeps each version in its own folder behind a link, and deletes the old one.
    #[cfg(unix)]
    #[test]
    fn an_app_that_moves_to_a_new_folder_is_found_there() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("app");
        let install = |version: &str| {
            let _ = fs::remove_file(&link);
            fs::create_dir(dir.path().join(version)).unwrap();
            fs::write(dir.path().join(version).join("app"), "same").unwrap();
            std::os::unix::fs::symlink(dir.path().join(version).join("app"), &link).unwrap();
        };
        let kept = Checked::new();
        let get = || kept.get(Build::at(&link).unwrap(), |p| Ok(p.to_path_buf()));
        install("1.0");
        assert!(get().unwrap().ends_with("1.0/app"));
        fs::remove_dir_all(dir.path().join("1.0")).unwrap();
        install("1.1");
        assert!(get().unwrap().ends_with("1.1/app"));
    }
    /// The first place that holds an app is used, a missing one says so, and one that isn't its
    /// maker's is never run.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn an_app_must_be_there_and_its_makers() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app");
        let place: &'static str = file.to_string_lossy().into_owned().leak();
        let app = App {
            places: vec!["/nowhere/app", place].leak(),
            maker: Maker {
                team: "NOBODY",
                identifier: Some("app"),
                publisher: "Nobody",
            },
            missing: Why::Missing.say("Install it"),
            unsigned: Why::Unsigned.say("Not theirs"),
        };
        assert_eq!(app.find(), Err(app.missing));
        fs::write(&file, "one").unwrap();
        let build = app.find().unwrap();
        assert_eq!(build.path, file.canonicalize().unwrap());
        assert_eq!(app.genuine(&build.path), Err(app.unsigned));
        let run = |_: &Path| panic!("an app that isn't its maker's was run");
        let line = ("1.", Why::Untested.say("Untested"));
        assert_eq!(app.tested(&build.path, line, run), Err(app.unsigned));
        #[cfg(target_os = "macos")]
        assert_eq!(app.find_genuine(), Err(app.unsigned));
    }
    #[test]
    fn places_are_in_the_users_folder_or_whole() {
        assert_eq!(
            whole("/usr/local/bin/ant"),
            Some("/usr/local/bin/ant".into())
        );
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin/ant"));
        assert_eq!(whole("~/.local/bin/ant"), home);
    }
}
