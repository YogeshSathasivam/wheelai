//! A warm Copilot: one locked-down `copilot --acp` process kept running, so an action waits only
//! for the model instead of Copilot's start-up (about six seconds).
//!
//! Every action gets a brand-new session, and that session's files are deleted once it answers.
//! The process runs with the same flags and throwaway home as a single run, has no tools, and is
//! replaced after ten idle minutes or 25 actions, taking its home and anything Copilot kept there
//! with it. Any tool call, permission request, request from Copilot or unknown update ends the
//! action and the process: it fails closed.
use super::copilot::{ISOLATION, executable, failure, home, session};
use super::*;
use std::{
    process::ChildStdin,
    sync::{Mutex, MutexGuard},
};
use tempfile::TempDir;

const IDLE: Duration = Duration::from_secs(600);
const USES: u32 = 25;

pub(crate) struct Warm {
    child: Proc,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
    home: TempDir,
    login: String,
    next: u64,
    used: Instant,
    uses: u32,
    /// A session made ahead of time, with its `session/new` reply.
    spare: Option<(String, Value)>,
}
impl Drop for Warm {
    fn drop(&mut self) {
        stop(&mut self.child)
    }
}
static WARM: Mutex<Option<Warm>> = Mutex::new(None);

fn lock() -> Check<MutexGuard<'static, Option<Warm>>> {
    WARM.lock().map_err(|_| "Provider unavailable")
}
/// A session id Copilot made; it names a folder, so anything unusual is refused.
fn session_id(v: &Value) -> Check<String> {
    v["result"]["sessionId"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        .map(String::from)
        .ok_or("Copilot could not finish. Try again.")
}

impl Warm {
    fn start(cancel: &AtomicBool) -> Check<Self> {
        let path = executable(cancel)?;
        let (home, login) = home()?;
        let mut args = vec![
            "--acp",
            "--no-ask-user",
            "--disable-client-telemetry",
            "--disallow-temp-dir",
        ];
        args.extend(ISOLATION);
        // Last, with no names: the model gets no tools at all.
        args.push("--available-tools");
        let mut child = session(&path, 30, cancel, home.path())?.spawn(home.path(), &args)?;
        let (Some(out), Some(stdin)) = (child.stdout.take(), child.stdin.take()) else {
            stop(&mut child);
            return Err("Cannot reach the AI");
        };
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut out = BufReader::new(out);
            let mut line = String::new();
            // One line may hold at most 4 MiB; a longer one ends the stream.
            while matches!((&mut out).take(4 << 20).read_line(&mut line), Ok(n) if n > 0)
                && line.ends_with('\n')
            {
                if tx.send(std::mem::take(&mut line)).is_err() {
                    break;
                }
            }
        });
        let mut warm = Warm {
            child,
            stdin,
            lines,
            home,
            login,
            next: 0,
            used: Instant::now(),
            uses: 0,
            spare: None,
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        warm.call(
            "initialize",
            json!({"protocolVersion": 1, "clientCapabilities": {}}),
            deadline,
            cancel,
            None,
        )?;
        warm.prepare(deadline, cancel)?;
        Ok(warm)
    }
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None)) && self.used.elapsed() < IDLE && self.uses < USES
    }
    /// Makes the next session now, so an action starts with one ready.
    fn prepare(&mut self, deadline: Instant, cancel: &AtomicBool) -> Check<()> {
        if self.spare.is_none() {
            let cwd = self.home.path().to_string_lossy().into_owned();
            let reply = self.call(
                "session/new",
                json!({"cwd": cwd, "mcpServers": []}),
                deadline,
                cancel,
                None,
            )?;
            self.spare = Some((session_id(&reply)?, reply));
        }
        Ok(())
    }
    /// Sends one request and waits for its reply. `answer` collects the session's message text;
    /// without it, any session update other than bookkeeping is refused.
    fn call(
        &mut self,
        method: &str,
        params: Value,
        deadline: Instant,
        cancel: &AtomicBool,
        mut answer: Option<(&str, &mut String)>,
    ) -> Check<Value> {
        self.next += 1;
        let id = self.next;
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.stdin
            .write_all(format!("{body}\n").as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|_| "Cannot reach the AI")?;
        loop {
            if cancel.load(Ordering::Acquire) {
                if let Some((sid, _)) = &answer {
                    let note = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": sid}});
                    let _ = self.stdin.write_all(format!("{note}\n").as_bytes());
                    let _ = self.stdin.flush();
                }
                return Err("Cancelled");
            }
            if Instant::now() >= deadline {
                return Err("The AI took too long. Try again.");
            }
            let line = match self.lines.recv_timeout(Duration::from_millis(20)) {
                Ok(line) => line,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("The AI closed unexpectedly"),
            };
            let m: Value = serde_json::from_str(&line).map_err(|_| "Malformed event")?;
            match (m["id"].as_u64(), m["method"].as_str()) {
                // Copilot asking WheelAI for anything (a permission, a file) is refused.
                (_, Some(m)) if m != "session/update" => {
                    return Err("Unexpected provider event. Request rejected.");
                }
                (None, Some(_)) => {
                    let u = &m["params"]["update"];
                    let current = answer
                        .as_ref()
                        .is_some_and(|(sid, _)| m["params"]["sessionId"] == *sid);
                    match u["sessionUpdate"].as_str() {
                        Some("agent_message_chunk") if current => {
                            if u["content"]["type"] != "text" {
                                return Err("Unexpected provider event. Request rejected.");
                            }
                            if let Some((_, text)) = answer.as_mut() {
                                text.push_str(u["content"]["text"].as_str().unwrap_or_default());
                                if text.len() > 262_144 {
                                    return Err("Response too long");
                                }
                            }
                        }
                        Some(
                            "agent_thought_chunk"
                            | "usage_update"
                            | "session_info_update"
                            | "config_option_update"
                            | "current_mode_update"
                            | "available_commands_update",
                        ) => {}
                        // Late chatter from a cancelled session is ignored; anything else ends it.
                        Some("agent_message_chunk") => {}
                        _ => return Err("Unexpected provider event. Request rejected."),
                    }
                }
                (Some(n), None) if n == id => {
                    if m["error"].is_object() {
                        return Err(failure(
                            &json!({"data": {"message": m["error"]["message"]}}),
                        ));
                    }
                    return Ok(m);
                }
                // A reply to an earlier, cancelled request.
                (Some(n), None) if n < id => {}
                _ => return Err("Unexpected provider event. Request rejected."),
            }
        }
    }
    fn ask(&mut self, model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
        let deadline = Instant::now() + Duration::from_secs(60);
        self.prepare(deadline, cancel)?;
        let (sid, _) = self.spare.take().ok_or("Provider unavailable")?;
        self.used = Instant::now();
        self.uses += 1;
        let set = |w: &mut Self, id: &str, value: &str| {
            w.call(
                "session/set_config_option",
                json!({"sessionId": sid, "configId": id, "value": value}),
                deadline,
                cancel,
                None,
            )
        };
        set(self, "model", &model.id)?;
        // GPT models take a low effort; other families keep their default.
        if model.id.starts_with("gpt-") {
            set(self, "reasoning_effort", "low")?;
        }
        let mut text = String::new();
        let result = self.call(
            "session/prompt",
            json!({"sessionId": sid, "prompt": [{"type": "text", "text": prompt}]}),
            deadline,
            cancel,
            Some((&sid, &mut text)),
        );
        // The session's own record of the prompt goes as soon as it has answered.
        let _ = std::fs::remove_dir_all(self.home.path().join("session-state").join(&sid));
        let result = result?;
        if result["result"]["stopReason"] != "end_turn" {
            return Err("Copilot could not finish. Try again.");
        }
        reply(&text)
    }
}

/// Runs `f` with a live warm Copilot, starting one when needed. A failure discards it, so the
/// next action starts clean.
fn with<T>(cancel: &AtomicBool, f: impl FnOnce(&mut Warm) -> Check<T>) -> Check<T> {
    let mut slot = lock()?;
    if !slot.as_mut().is_some_and(Warm::alive) {
        *slot = None;
        *slot = Some(Warm::start(cancel)?);
        reaper();
    }
    let warm = slot.as_mut().ok_or("Provider unavailable")?;
    let result = f(warm);
    if result.is_err() {
        *slot = None;
    }
    result
}
static REAPING: AtomicBool = AtomicBool::new(false);
/// Ends an idle warm Copilot so it does not linger after use. One runs at a time.
fn reaper() {
    if REAPING.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(|| {
        let _done = Done;
        loop {
            thread::sleep(Duration::from_secs(60));
            let Ok(mut slot) = lock() else { return };
            if !slot.as_mut().is_some_and(Warm::alive) {
                *slot = None;
                return;
            }
        }
    });
}

struct Done;
impl Drop for Done {
    fn drop(&mut self) {
        REAPING.store(false, Ordering::Release)
    }
}

/// The signed-in login and a `session/new` reply listing the models; leaves Copilot warm.
pub(crate) fn catalog(cancel: &AtomicBool) -> Check<(String, Value)> {
    with(cancel, |w| {
        let deadline = Instant::now() + Duration::from_secs(30);
        w.prepare(deadline, cancel)?;
        let reply = w
            .spare
            .as_ref()
            .map(|(_, r)| r.clone())
            .ok_or("Provider unavailable")?;
        Ok((w.login.clone(), reply))
    })
}
pub(crate) fn ask(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    let answer = with(cancel, |w| w.ask(model, prompt, cancel));
    // The next action's session is made now, while the user reads this one.
    if answer.is_ok() {
        prewarm()
    }
    answer
}
static WARMING: AtomicBool = AtomicBool::new(false);
/// Starts Copilot, or makes its next session, in the background, so an action that's about to
/// run doesn't wait for either. Sends nothing to the model.
pub fn prewarm() {
    if WARMING.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(|| {
        let cancel = AtomicBool::new(false);
        let _ = with(&cancel, |w| {
            w.used = Instant::now();
            w.prepare(Instant::now() + Duration::from_secs(30), &cancel)
        });
        WARMING.store(false, Ordering::Release)
    });
}
/// Ends the warm Copilot now, as on quit or sign-out.
pub fn shutdown() {
    if let Ok(mut slot) = lock() {
        *slot = None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_ids_are_plain() {
        let ok = json!({"result": {"sessionId": "3f2a-11"}});
        assert_eq!(session_id(&ok).unwrap(), "3f2a-11");
        for bad in ["", "../x", "a/b", "a b"] {
            assert!(session_id(&json!({"result": {"sessionId": bad}})).is_err());
        }
    }
}
