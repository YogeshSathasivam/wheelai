//! One run of a provider's app: started with a cleared environment, spoken to over its input and
//! output, and stopped with everything it started when it's done, cancelled or out of time.
#[cfg(windows)]
use crate::win;
use crate::{CANCELLED, Check, Why, fault::UNREACHED};
use serde_json::Value;
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    ops::{Deref, DerefMut},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// One provider process: a cleared environment, its own process group and a hard deadline. On
/// Windows it can't start other programs unless it's signing in, which opens the browser.
pub(crate) struct Session<'a> {
    executable: &'a Path,
    deadline: Instant,
    cancel: &'a AtomicBool,
    env: Vec<(&'static str, OsString)>,
    #[cfg_attr(not(windows), allow(dead_code))]
    signing_in: bool,
}
impl<'a> Session<'a> {
    pub(crate) fn new(executable: &'a Path, seconds: u64, cancel: &'a AtomicBool) -> Check<Self> {
        if cancel.load(Ordering::Acquire) {
            return Err(CANCELLED);
        }
        Ok(Self {
            executable,
            deadline: Instant::now() + Duration::from_secs(seconds),
            cancel,
            env: vec![],
            signing_in: false,
        })
    }
    /// Lets the provider start other programs, such as the browser for its sign-in.
    pub(crate) fn signing_in(mut self) -> Self {
        self.signing_in = true;
        self
    }
    pub(crate) fn env(mut self, key: &'static str, value: impl Into<OsString>) -> Self {
        self.env.push((key, value.into()));
        self
    }
    pub(crate) fn spawn(&self, dir: &Path, args: &[&str]) -> Check<Proc> {
        if self.cancel.load(Ordering::Acquire) {
            return Err(CANCELLED);
        }
        let mut command = Command::new(self.executable);
        command.current_dir(dir).env_clear();
        #[cfg(windows)]
        {
            // Only what Windows itself and the CLIs need to start, find the user's profile and
            // reach the network; temporary files go to the throwaway folder.
            let root = std::env::var_os("SystemRoot").ok_or("Missing home")?;
            let mut path = std::path::PathBuf::from(&root)
                .join("System32")
                .into_os_string();
            path.push(";");
            path.push(&root);
            command
                .env("SystemRoot", &root)
                .env("windir", &root)
                .env("PATH", path)
                .env("USERPROFILE", user_home().ok_or("Missing home")?)
                .env("TEMP", dir)
                .env("TMP", dir);
            for key in [
                "HOMEDRIVE",
                "HOMEPATH",
                "APPDATA",
                "LOCALAPPDATA",
                "PATHEXT",
            ] {
                if let Some(value) = std::env::var_os(key) {
                    command.env(key, value);
                }
            }
        }
        #[cfg(not(windows))]
        command
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", user_home().ok_or("Missing home")?)
            .env("TMPDIR", dir);
        command.envs(self.env.iter().map(|(k, v)| (k, v)));
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            let (child, job) = win::spawn(&mut command, self.signing_in)?;
            Ok(Proc { child, job })
        }
        #[cfg(not(windows))]
        command
            .spawn()
            .map(|child| Proc { child })
            .map_err(|_| Why::Launch.say("Cannot launch the AI provider"))
    }
    pub(crate) fn expired(&self, child: &mut Proc) -> Check<()> {
        if self.cancel.load(Ordering::Acquire) || Instant::now() >= self.deadline {
            stop(child);
            return Err(if self.cancel.load(Ordering::Acquire) {
                CANCELLED
            } else {
                Why::Late.say("The AI took too long. Try again.")
            });
        }
        Ok(())
    }
    /// Sends `input`, closes stdin and waits for exit. Returns the exit status and at most
    /// 256 KiB of stdout.
    pub(crate) fn invoke(&self, dir: &Path, args: &[&str], input: &str) -> Check<(bool, Vec<u8>)> {
        self.invoke_up_to(dir, args, input, 262144)
    }
    /// [`Session::invoke`], reading at most `limit` bytes of stdout.
    pub(crate) fn invoke_up_to(
        &self,
        dir: &Path,
        args: &[&str],
        input: &str,
        limit: usize,
    ) -> Check<(bool, Vec<u8>)> {
        let mut child = self.spawn(dir, args)?;
        let mut out = child
            .stdout
            .take()
            .ok_or(Why::Broken.say("Cannot read the AI"))?
            .take(limit as u64 + 1);
        let reader = thread::spawn(move || {
            let mut b = Vec::new();
            out.read_to_end(&mut b).map(|_| b)
        });
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut stdin| stdin.write_all(input.as_bytes()).is_ok());
        if !sent {
            stop(&mut child);
            return Err(UNREACHED);
        }
        let ok = loop {
            self.expired(&mut child)?;
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(_) => {
                    stop(&mut child);
                    return Err(Why::Broken.say("Provider unavailable"));
                }
            }
        };
        for _ in 0..10 {
            if reader.is_finished() {
                break;
            }
            thread::sleep(Duration::from_millis(10))
        }
        if !reader.is_finished() {
            return Err("Incomplete response".into());
        }
        let data = reader
            .join()
            .map_err(|_| "Read failed")?
            .map_err(|_| "Read failed")?;
        if data.len() > limit {
            return Err("Response too long".into());
        }
        Ok((ok, data))
    }
    /// Sends `input`, closes stdin and returns the output up to the line `last` recognises, or
    /// all of it, 256 KiB at most. The answer doesn't wait for the process, which gets a moment
    /// to close by itself, with its folder, before it's stopped.
    pub(crate) fn ask(
        &self,
        dir: tempfile::TempDir,
        args: &[&str],
        input: &str,
        last: fn(&str) -> bool,
    ) -> Check<Vec<u8>> {
        const LIMIT: usize = 262_144;
        let mut child = self.spawn(dir.path(), args)?;
        let out = lines(&mut child, LIMIT as u64 + 1)?;
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut stdin| stdin.write_all(input.as_bytes()).is_ok());
        if !sent {
            stop(&mut child);
            return Err(UNREACHED);
        }
        let mut data = String::new();
        loop {
            self.expired(&mut child)?;
            match out.recv_timeout(Duration::from_millis(20)) {
                Ok(line) => {
                    data.push_str(&line);
                    if data.len() > LIMIT {
                        stop(&mut child);
                        return Err("Response too long".into());
                    }
                    if last(&line) {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        thread::spawn(move || {
            for _ in 0..100 {
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                thread::sleep(Duration::from_millis(20))
            }
            stop(&mut child);
            drop(dir)
        });
        Ok(data.into_bytes())
    }
    /// Sends JSON-RPC `requests` with stdin held open and returns the responses with the `want`
    /// ids, in that order, then stops the process.
    pub(crate) fn converse(
        &self,
        dir: &Path,
        args: &[&str],
        requests: &[Value],
        want: &[u64],
    ) -> Check<Vec<Value>> {
        let mut child = self.spawn(dir, args)?;
        let rx = lines(&mut child, 4 << 20)?;
        let Some(mut stdin) = child.stdin.take() else {
            stop(&mut child);
            return Err(UNREACHED);
        };
        let body: String = requests.iter().map(|r| format!("{r}\n")).collect();
        if stdin
            .write_all(body.as_bytes())
            .and_then(|_| stdin.flush())
            .is_err()
        {
            stop(&mut child);
            return Err(UNREACHED);
        }
        let mut found: Vec<Option<Value>> = vec![None; want.len()];
        while found.iter().any(Option::is_none) {
            self.expired(&mut child)?;
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(line) => {
                    let Ok(value) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    if let Some(i) = value["id"]
                        .as_u64()
                        .and_then(|id| want.iter().position(|w| *w == id))
                    {
                        found[i] = Some(value)
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    stop(&mut child);
                    return Err("The AI closed unexpectedly".into());
                }
            }
        }
        drop(stdin);
        stop(&mut child);
        Ok(found.into_iter().flatten().collect())
    }
}
/// The process's output a line at a time, `limit` bytes at most. It ends when the output does.
fn lines(child: &mut Proc, limit: u64) -> Check<mpsc::Receiver<String>> {
    let out = child
        .stdout
        .take()
        .ok_or(Why::Broken.say("Cannot read the AI"))?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut out = BufReader::new(out.take(limit));
        let mut line = String::new();
        while matches!(out.read_line(&mut line), Ok(n) if n > 0) {
            if tx.send(std::mem::take(&mut line)).is_err() {
                break;
            }
        }
    });
    Ok(rx)
}
/// A running provider; on Windows with the Job Object that holds its process tree.
pub(crate) struct Proc {
    child: Child,
    #[cfg(windows)]
    job: win::Job,
}
impl Deref for Proc {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.child
    }
}
impl DerefMut for Proc {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}
/// The user's home folder: `USERPROFILE` on Windows, `HOME` elsewhere.
pub(crate) fn user_home() -> Option<OsString> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}
/// Ends the provider and everything it started.
pub(crate) fn stop(child: &mut Proc) {
    #[cfg(unix)]
    // SAFETY: the child owns a fresh process group and has not been reaped.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    child.job.stop();
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn an_answer_doesnt_wait_for_the_app_to_close() {
        let cancel = AtomicBool::new(false);
        let shell = Path::new("/bin/sh");
        let run = |script: &str, seconds| {
            let dir = tempfile::tempdir().unwrap();
            let last: fn(&str) -> bool = |l| l.contains("end");
            Session::new(shell, seconds, &cancel)
                .unwrap()
                .ask(dir, &["-c", script], "hi\n", last)
                .map(|out| String::from_utf8(out).unwrap())
        };
        let start = Instant::now();
        let slow = run("read x; echo $x; echo end; sleep 5; echo late", 10);
        assert_eq!(slow.as_deref(), Ok("hi\nend\n"));
        assert!(start.elapsed() < Duration::from_secs(3));
        // One that closes early gives what it wrote, for the caller to refuse.
        assert_eq!(run("read x; echo part", 10).as_deref(), Ok("part\n"));
        let late = run("read x; sleep 5", 0);
        assert_eq!(late, Err(Why::Late.say("The AI took too long. Try again.")));
    }
    /// Every way of talking to an app, each running `script`.
    fn each(script: &str, seconds: u64, cancel: &AtomicBool) -> [Check<()>; 3] {
        let dir = || tempfile::tempdir().unwrap();
        let session = || Session::new(Path::new("/bin/sh"), seconds, cancel);
        let args = ["-c", script];
        thread::scope(|s| {
            let invoke = s.spawn(|| session()?.invoke(dir().path(), &args, "hi").map(|_| ()));
            let ask = s.spawn(|| session()?.ask(dir(), &args, "hi", |_| false).map(|_| ()));
            let talk = s.spawn(|| {
                let hello = serde_json::json!({"id": 1});
                let said = session()?.converse(dir().path(), &args, &[hello], &[1]);
                said.map(|_| ())
            });
            [invoke, ask, talk].map(|t| t.join().unwrap())
        })
    }
    #[test]
    fn an_app_that_never_answers_runs_out_of_time() {
        let start = Instant::now();
        let late = Err(Why::Late.say("The AI took too long. Try again."));
        let never = AtomicBool::new(false);
        assert_eq!(each("sleep 30", 1, &never), [late; 3]);
        let took = start.elapsed();
        assert!(took >= Duration::from_secs(1) && took < Duration::from_secs(10));
    }
    #[test]
    fn cancelling_stops_an_app_at_once() {
        let cancel = AtomicBool::new(false);
        let start = Instant::now();
        let ended = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                cancel.store(true, Ordering::Release)
            });
            each("sleep 30", 60, &cancel)
        });
        assert_eq!(ended, [Err(CANCELLED); 3]);
        assert!(start.elapsed() < Duration::from_secs(10));
        // Already cancelled, nothing starts.
        let ran = tempfile::tempdir().unwrap().path().join("ran");
        let script = format!("touch '{}'", ran.display());
        assert_eq!(each(&script, 60, &cancel), [Err(CANCELLED); 3]);
        assert!(!ran.exists());
    }
    /// An app's own helpers end with it, so nothing goes on reading the text or using the plan.
    #[test]
    fn stopping_an_app_stops_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let session = Session::new(Path::new("/bin/sh"), 1, &cancel).unwrap();
        let script = "sleep 30 & echo $! > helper; wait";
        assert!(session.invoke(dir.path(), &["-c", script], "").is_err());
        let pid = std::fs::read_to_string(dir.path().join("helper")).unwrap();
        let pid: i32 = pid.trim().parse().unwrap();
        // SAFETY: signal 0 only asks whether the process is there.
        let there = || unsafe { libc::kill(pid, 0) == 0 };
        let gone = (0..100).any(|_| {
            thread::sleep(Duration::from_millis(20));
            !there()
        });
        assert!(gone, "its helper went on running");
    }
}
