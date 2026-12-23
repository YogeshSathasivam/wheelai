//! Finding an AI app on disk and remembering that it was checked, until the file changes: these
//! apps update themselves while WheelAI is open, into a new folder or over the old file.
use crate::{Check, Why};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

/// One build of an app: where it really is, and what tells it apart from the next one there.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Build {
    pub path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
}
/// The build at the first of `places` that holds one, with links followed.
pub(crate) fn find(places: impl IntoIterator<Item = PathBuf>) -> Option<Build> {
    places.into_iter().find_map(|p| {
        let path = p.canonicalize().ok()?;
        let meta = path.metadata().ok()?;
        Some(Build {
            size: meta.len(),
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            path,
        })
    })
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
        let Some(build) = find([path.to_path_buf()]) else {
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
        let (gone, app) = (dir.path().join("gone"), dir.path().join("app"));
        let places = || [gone.clone(), app.clone()];
        assert_eq!(find(places()), None);
        fs::write(&app, "one").unwrap();
        let (kept, checks) = (Checked::new(), Cell::new(0));
        let get = |ok: bool| {
            kept.get(find(places()).unwrap(), |path| {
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
        let get = || kept.get(find([link.clone()]).unwrap(), |p| Ok(p.to_path_buf()));
        install("1.0");
        assert!(get().unwrap().ends_with("1.0/app"));
        fs::remove_dir_all(dir.path().join("1.0")).unwrap();
        install("1.1");
        assert!(get().unwrap().ends_with("1.1/app"));
    }
}
