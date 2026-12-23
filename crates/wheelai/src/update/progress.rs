//! How far an update's download has got. `curl` fetches it, so its progress is the size of the
//! file so far against the size GitHub lists. That size is only for show: the SHA-256 decides
//! whether the file is good.
use std::{
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

/// Time limits for a large file, for `curl`: it gives up once a download stalls, not because a
/// connection is slow.
pub const PATIENT: &[&str] = &[
    "--max-time",
    "1800",
    "--speed-limit",
    "1024",
    "--speed-time",
    "30",
];
/// Time limits for a small reply.
pub const BRIEF: &[&str] = &["--max-time", "300"];

/// The whole percentage of `size` that `len` is. It stays below 100 until `curl` says it's done,
/// and is `None` when the size isn't known.
fn percent(len: u64, size: Option<u64>) -> Option<u8> {
    let size = size.filter(|s| *s > 0)?;
    Some((u128::from(len) * 100 / u128::from(size)).min(99) as u8)
}

/// Runs `curl`, which writes `to`, and tells `tell` each time its percentage of `size` goes up.
/// Once `stop` says so, `curl` ends too.
pub fn watch(
    curl: &mut Command,
    to: &Path,
    size: Option<u64>,
    tell: &dyn Fn(Option<u8>),
    stop: &dyn Fn() -> bool,
) -> Result<(), ()> {
    let mut child = curl
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let mut said = percent(0, size);
    tell(said);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success().then_some(()).ok_or(()),
            Ok(None) if !stop() => {}
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(());
            }
        }
        // A retry starts the file again; the percentage waits for it to catch up.
        let now = percent(std::fs::metadata(to).map_or(0, |m| m.len()), size);
        if now > said {
            said = now;
            tell(said)
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percentages_stay_in_range() {
        assert_eq!(percent(0, Some(200)), Some(0));
        assert_eq!(percent(91, Some(200)), Some(45));
        // Never done before `curl` is, even when GitHub's size is too small.
        assert_eq!(percent(200, Some(200)), Some(99));
        assert_eq!(percent(u64::MAX, Some(1)), Some(99));
        assert_eq!(percent(50, None), None);
        assert_eq!(percent(50, Some(0)), None);
    }
    /// Writes a file in three parts, going back to an empty one after the second as a retry does.
    #[cfg(unix)]
    #[test]
    fn a_download_only_ever_goes_up() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("file");
        let run = |script: &str, size| {
            let said = std::cell::RefCell::new(vec![]);
            let mut c = Command::new("/bin/sh");
            c.args(["-c", script]).arg(&to);
            let done = watch(&mut c, &to, size, &|p| said.borrow_mut().push(p), &|| false);
            (done, said.into_inner())
        };
        let script = "printf 12345 >\"$0\"; sleep 0.6; printf 12 >\"$0\"; sleep 0.6; \
                      printf 12345678 >\"$0\"; sleep 0.6";
        let (done, said) = run(script, Some(10));
        assert_eq!(done, Ok(()));
        assert_eq!(said, [Some(0), Some(50), Some(80)]);
        assert_eq!(run(script, None), (Ok(()), vec![None]));
        assert_eq!(run("exit 1", Some(10)).0, Err(()));
        let start = std::time::Instant::now();
        let mut slow = Command::new("/bin/sleep");
        assert_eq!(watch(slow.arg("20"), &to, None, &|_| {}, &|| true), Err(()));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
