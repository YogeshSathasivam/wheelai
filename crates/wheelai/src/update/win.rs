//! Windows updates. A check downloads the release's zip for this architecture, verifies its
//! SHA-256, unpacks it and checks the new `wheelai.exe`: its version and, when the installed one
//! is signed, the same Authenticode signer. On restart or quit the new exe installs itself with
//! Rune's per-user installer (`--install-windows --payload`), which closes this copy, swaps the
//! install folder and updates the entry in Settings ▸ Apps. Every step fails closed.
use super::{
    Update, VERSION,
    release::{DAMAGED, FOLDER, FOREIGN, Release, Source, UNSIGNED, intact},
};
use rune_update::win_install::{extract_archive, read_pe_version};
use std::{
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use wheelai_ai::{Signer, signer};

const EXE: &str = "wheelai.exe";
/// The verified update waiting to install itself: the new exe and the zip it installs.
static STAGED: Mutex<Option<(PathBuf, PathBuf)>> = Mutex::new(None);
static APPLIED: AtomicBool = AtomicBool::new(false);

/// Where an update waits, beside the install folder: `%LOCALAPPDATA%\Programs\.WheelAI-update`.
fn stage_dir() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(Path::new(&local).join("Programs").join(".WheelAI-update"))
}
/// How release assets name this system.
const SYSTEM: &str = if cfg!(target_arch = "aarch64") {
    "windows-arm64"
} else {
    "windows-x64"
};

pub(super) fn run(tell: &dyn Fn(Update)) -> Result<Option<String>, &'static str> {
    let stage = stage_dir().ok_or("Can't find the folder WheelAI is installed in.")?;
    let exe = std::env::current_exe().map_err(|_| "Can't find the running WheelAI.")?;
    let found = download(&Source::github(), &stage, &exe, VERSION, tell)?;
    Ok(found.map(|(version, new, zip)| {
        *STAGED.lock().unwrap_or_else(|e| e.into_inner()) = Some((new, zip));
        version
    }))
}

/// Removes an update left from an earlier run: installed already, or never used.
pub(super) fn tidy() {
    let staged = STAGED.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if let Some(stage) = stage_dir().filter(|_| !staged) {
        let _ = std::fs::remove_dir_all(stage);
    }
}

/// Hands the verified update to its installer, which waits for this copy to close. `launch`
/// opens WheelAI again afterwards. Returns whether an installer started; runs at most once.
pub(super) fn apply(launch: bool) -> bool {
    let Some((new, zip)) = STAGED.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return false;
    };
    if APPLIED.swap(true, Ordering::SeqCst) {
        return true;
    }
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let mut c = Command::new(&new);
    c.args(["--install-windows", "--quiet", "--payload"])
        .arg(&zip)
        .current_dir(new.parent().unwrap_or(Path::new(".")))
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    if !launch {
        c.arg("--no-launch");
    }
    let started = c.spawn().is_ok();
    if !started {
        APPLIED.store(false, Ordering::SeqCst)
    }
    started
}

/// Downloads and verifies the latest release's zip for this architecture into `stage` when it is
/// newer than `current`, replacing whatever was there, telling `tell` as it goes. Returns the
/// version, the new exe and the zip.
fn download(
    from: &Source,
    stage: &Path,
    running: &Path,
    current: &str,
    tell: &dyn Fn(Update),
) -> Result<Option<(String, PathBuf, PathBuf)>, &'static str> {
    let Some(release) = Release::newer_than(current, from, SYSTEM)? else {
        return Ok(None);
    };
    if stage.exists() {
        std::fs::remove_dir_all(stage).map_err(|_| FOLDER)?;
    }
    std::fs::create_dir_all(stage).map_err(|_| FOLDER)?;
    let result = release.download(stage, tell).and_then(|zip| {
        tell(Update::Installing(release.version.clone()));
        verify_download(&release, stage, zip, running)
    });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(stage);
    }
    result.map(|(new, zip)| Some((release.version, new, zip)))
}

/// Checks the downloaded `zip` and the build inside it. Returns the new exe and the zip.
fn verify_download(
    release: &Release,
    stage: &Path,
    zip: PathBuf,
    running: &Path,
) -> Result<(PathBuf, PathBuf), &'static str> {
    intact(&zip, &release.sum()?)?;
    let unpacked = stage.join("unpacked");
    extract_archive(&zip, &unpacked).map_err(|_| DAMAGED)?;
    // One folder holding the exe, as `rune bundle` packs it.
    let entries: Vec<_> = std::fs::read_dir(&unpacked)
        .map_err(|_| DAMAGED)?
        .collect::<Result<_, _>>()
        .map_err(|_| DAMAGED)?;
    let [folder] = entries.as_slice() else {
        return Err(FOREIGN);
    };
    let new = folder.path().join(EXE);
    if !plain_file(&folder.path(), true) || !plain_file(&new, false) {
        return Err(FOREIGN);
    }
    if read_pe_version(&new).as_deref() != Some(&*release.version) {
        return Err(FOREIGN);
    }
    verify(running, &new)?;
    Ok((new, zip))
}

/// A real file or folder, not a link or other reparse point.
fn plain_file(path: &Path, dir: bool) -> bool {
    const REPARSE: u32 = 0x0400;
    std::fs::symlink_metadata(path).is_ok_and(|m| {
        !m.file_type().is_symlink()
            && m.file_attributes() & REPARSE == 0
            && if dir { m.is_dir() } else { m.is_file() }
    })
}

/// When the installed WheelAI is signed, the update must be signed by the same certificate
/// subject. An unsigned install relies on HTTPS and the SHA-256, as an ad hoc Mac build does;
/// a signature that doesn't verify is always refused.
fn verify(running: &Path, new: &Path) -> Result<(), &'static str> {
    const OFFLINE: &str = "Couldn't check the update's signature. WheelAI will try again later.";
    match (signer(running), signer(new)) {
        (Signer::Offline, _) | (_, Signer::Offline) => Err(OFFLINE),
        (
            Signer::Signed { name, organization },
            Signer::Signed {
                name: n,
                organization: o,
            },
        ) if n == name && o == organization => Ok(()),
        (Signer::Unsigned, Signer::Unsigned | Signer::Signed { .. }) => Ok(()),
        _ => Err(UNSIGNED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::release::{parse, sha256};

    /// Packs this test binary, which carries the version build.rs stamps, as a local
    /// "release", then checks that a damaged download, a foreign host and a wrong version are
    /// refused and a good one is staged with its exe.
    #[test]
    fn stages_and_refuses_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let me = std::env::current_exe().unwrap();
        let version = read_pe_version(&me).expect("build.rs stamps a version");
        let build = root.join("build").join("wheelai-windows");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::copy(&me, build.join(EXE)).unwrap();
        let releases = root.join("download");
        std::fs::create_dir_all(&releases).unwrap();
        let zip_name = format!("WheelAI-{version}-{SYSTEM}.zip");
        let zip = releases.join(&zip_name);
        let tar = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        let packed = Command::new(tar)
            .arg("-a")
            .arg("-cf")
            .arg(&zip)
            .arg("-C")
            .arg(root.join("build"))
            .arg("wheelai-windows")
            .status()
            .unwrap();
        assert!(packed.success());
        let prefix = format!("file:///{}/", releases.display()).replace('\\', "/");
        let publish = |tag: &str, sum: &str| {
            std::fs::write(
                releases.join(format!("{zip_name}.sha256")),
                format!("{sum}  {zip_name}\n"),
            )
            .unwrap();
            let feed = serde_json::json!({
                "tag_name": tag,
                "assets": [
                    {"name": zip_name, "browser_download_url": format!("{prefix}{zip_name}")},
                    {"name": format!("{zip_name}.sha256"), "browser_download_url": format!("{prefix}{zip_name}.sha256")},
                ]
            });
            std::fs::write(releases.join("latest.json"), feed.to_string()).unwrap();
            format!("{prefix}latest.json")
        };
        let stage = root.join("stage");
        let good = sha256(&zip).unwrap();
        let tag = format!("v{version}");

        // What each try said it was doing, without the percentages, which depend on timing.
        let said = std::cell::RefCell::new(vec![]);
        let download = |feed: &str, prefix: &str, stage: &Path, me: &Path, current: &str| {
            said.borrow_mut().clear();
            let from = Source {
                feed: feed.into(),
                prefix: prefix.into(),
            };
            download(&from, stage, me, current, &|step| {
                let step = match step {
                    Update::Downloading(..) => "download",
                    Update::Installing(_) => "install",
                    other => panic!("{other:?}"),
                };
                let mut said = said.borrow_mut();
                if said.last() != Some(&step) {
                    said.push(step)
                }
            })
        };
        let feed = publish(&tag, &"0".repeat(64));
        assert_eq!(
            download(&feed, &prefix, &stage, &me, "0.0.1"),
            Err("The update was damaged in transit, so it wasn't installed.")
        );
        assert!(!stage.exists());
        let feed = publish(&tag, &good);
        assert_eq!(
            download(&feed, "https://github.com/", &stage, &me, "0.0.1"),
            Err("The latest release has no Windows download yet.")
        );
        assert_eq!(download(&feed, &prefix, &stage, &me, &version), Ok(None));
        assert!(said.borrow().is_empty());
        let (v, new, staged_zip) = download(&feed, &prefix, &stage, &me, "0.0.1")
            .unwrap()
            .unwrap();
        assert_eq!(v, version);
        assert_eq!(*said.borrow(), ["download", "install"]);
        assert_eq!(new, stage.join(r"unpacked\wheelai-windows").join(EXE));
        assert!(new.is_file() && staged_zip.is_file());
        // A release whose exe says another version isn't this build.
        let (a, b, c) = parse(&version).unwrap();
        let other = format!("{a}.{b}.{}", c + 1);
        std::fs::rename(&zip, releases.join(zip_name.replace(&version, &other))).unwrap();
        let renamed = zip_name.replace(&version, &other);
        let feed = serde_json::json!({
            "tag_name": format!("v{other}"),
            "assets": [
                {"name": renamed, "browser_download_url": format!("{prefix}{renamed}")},
                {"name": format!("{renamed}.sha256"), "browser_download_url": format!("{prefix}{zip_name}.sha256")},
            ]
        });
        std::fs::write(releases.join("other.json"), feed.to_string()).unwrap();
        assert_eq!(
            download(
                &format!("{prefix}other.json"),
                &prefix,
                &stage,
                &me,
                "0.0.1"
            ),
            Err("The update isn't a WheelAI build, so it wasn't installed.")
        );
        assert!(!stage.exists());
    }
}
