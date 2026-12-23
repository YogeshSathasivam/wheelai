//! Finding an AI app on disk and remembering that it was checked, until the file changes: these
//! apps update themselves while WheelAI is open, into a new folder or over the old file.
use crate::Check;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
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
        let kept = || self.0.lock().map_err(|_| "Provider unavailable");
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

#[cfg(test)]
mod tests {
    use super::*;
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
                ok.then(|| fs::read_to_string(path).unwrap()).ok_or("bad")
            })
        };
        assert_eq!(*get(true).unwrap(), "one");
        assert_eq!(*get(true).unwrap(), "one");
        assert_eq!(checks.get(), 1);
        // Updated in place: a build that fails its check never runs on the old one's pass.
        fs::write(&app, "two, longer").unwrap();
        assert_eq!(get(false).err(), Some("bad"));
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
