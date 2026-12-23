//! The Agent Client Protocol engine shared by the AI apps that speak it. Each app is a short
//! [`Recipe`]: how to find and start it locked down, and how to read its failures.
//!
//! One app process is kept warm, so an action waits only for the model instead of the app's
//! start-up. Every action gets a brand-new session in a throwaway folder, and that session's
//! record is deleted once it answers. WheelAI offers the app no capabilities: no files, no
//! terminal, no tools. Any tool call, permission request, request from the app or unknown update
//! ends the action and the process: it fails closed. A process ends after two idle minutes or its
//! recipe's number of actions, taking its throwaway folder with it, and one started only to read
//! the account ends right after: these apps hold a hundred megabytes or more.
use super::*;
use crate::session::{Proc, stop};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::ChildStdin,
    sync::{Arc, Mutex, MutexGuard, TryLockError, mpsc},
    time::Instant,
};
use tempfile::TempDir;

const IDLE: Duration = Duration::from_secs(120);
/// How often the reaper looks for an idle app.
const REAP: Duration = Duration::from_secs(15);
/// How many apps can be warm at once: one slot per recipe.
const SLOTS: usize = 2;

/// How to start an app, ready to speak ACP on stdio.
pub(crate) struct Launch {
    pub path: Arc<PathBuf>,
    pub args: Vec<String>,
    pub env: Vec<(&'static str, OsString)>,
    /// The throwaway folder the app runs in and its sessions start in.
    pub home: TempDir,
    /// Who is signed in, for the AI page.
    pub login: String,
}
/// One AI app on the shared engine.
pub(crate) struct Recipe {
    /// Its warm slot, below [`SLOTS`].
    pub slot: usize,
    /// Finds the signed app and prepares a locked-down start.
    pub launch: fn(&AtomicBool) -> Check<Launch>,
    /// The app's own error message, in WheelAI's words. The raw message is never shown or logged.
    pub failure: fn(&str) -> Fault,
    /// What to say when a session ends without an answer.
    pub unfinished: Fault,
    /// A reasoning effort to ask for with a model, when the app takes one: its config option and
    /// value.
    pub effort: fn(&str) -> Option<(&'static str, &'static str)>,
    /// Deletes what the app kept of a session in its throwaway folder.
    pub forget: fn(&Path, &str),
    /// How many actions one process runs before it's replaced, folder and all.
    pub uses: u32,
}

pub(crate) struct Warm {
    child: Proc,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
    home: TempDir,
    login: String,
    slot: usize,
    unfinished: Fault,
    failure: fn(&str) -> Fault,
    next: u64,
    used: Instant,
    uses: u32,
    limit: u32,
    /// A session made ahead of time, with its `session/new` reply.
    spare: Option<(String, Value)>,
}
impl Drop for Warm {
    fn drop(&mut self) {
        stop(&mut self.child)
    }
}
static WARM: [Mutex<Option<Warm>>; SLOTS] = [const { Mutex::new(None) }; SLOTS];
static REAPING: [AtomicBool; SLOTS] = [const { AtomicBool::new(false) }; SLOTS];
static WARMING: [AtomicBool; SLOTS] = [const { AtomicBool::new(false) }; SLOTS];
/// Raised as WheelAI quits: whatever an app is doing ends, and no app starts again.
static ENDING: [AtomicBool; SLOTS] = [const { AtomicBool::new(false) }; SLOTS];
/// The longest quitting waits for an app that's busy starting.
const LAST_CALL: Duration = Duration::from_secs(1);

fn lock(slot: usize) -> Check<MutexGuard<'static, Option<Warm>>> {
    WARM[slot]
        .lock()
        .map_err(|_| Why::Broken.say("Provider unavailable"))
}
/// A session id the app made; it may name a folder, so anything unusual is refused.
fn session_id(v: &Value) -> Option<String> {
    v["result"]["sessionId"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        .map(String::from)
}
/// How a session picks its model: the `model` config option when the app offers one, else the
/// session's model list.
fn chooser(reply: &Value) -> Option<&'static str> {
    let options = reply["result"]["configOptions"].as_array();
    if options.is_some_and(|o| o.iter().any(|o| o["id"] == "model")) {
        Some("session/set_config_option")
    } else if reply["result"]["models"]["availableModels"].is_array() {
        Some("session/set_model")
    } else {
        None
    }
}

impl Warm {
    fn start(r: &Recipe, cancel: &AtomicBool) -> Check<Self> {
        let Launch {
            path,
            args,
            env,
            home,
            login,
        } = (r.launch)(cancel)?;
        if ENDING[r.slot].load(Ordering::Acquire) {
            return Err(CANCELLED);
        }
        let mut session = Session::new(&path, 30, cancel)?;
        for (k, v) in env {
            session = session.env(k, v)
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut child = session.spawn(home.path(), &args)?;
        let (Some(out), Some(stdin)) = (child.stdout.take(), child.stdin.take()) else {
            stop(&mut child);
            return Err(UNREACHED);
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
            slot: r.slot,
            unfinished: r.unfinished,
            failure: r.failure,
            next: 0,
            used: Instant::now(),
            uses: 0,
            limit: r.uses,
            spare: None,
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        // No capabilities: the app may not read or write files or run a terminal through us.
        let capabilities =
            json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false});
        warm.call(
            "initialize",
            json!({"protocolVersion": 1, "clientCapabilities": capabilities}),
            deadline,
            cancel,
            None,
        )?;
        warm.prepare(deadline, cancel)?;
        Ok(warm)
    }
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
            && self.used.elapsed() < IDLE
            && self.uses < self.limit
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
            let sid = session_id(&reply).ok_or(self.unfinished)?;
            self.spare = Some((sid, reply));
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
            .map_err(|_| UNREACHED)?;
        loop {
            if cancel.load(Ordering::Acquire) {
                if let Some((sid, _)) = &answer {
                    let note = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": sid}});
                    let _ = self.stdin.write_all(format!("{note}\n").as_bytes());
                    let _ = self.stdin.flush();
                }
                return Err(CANCELLED);
            }
            if ENDING[self.slot].load(Ordering::Acquire) {
                return Err(CANCELLED);
            }
            if Instant::now() >= deadline {
                return Err(Why::Late.say("The AI took too long. Try again."));
            }
            let line = match self.lines.recv_timeout(Duration::from_millis(20)) {
                Ok(line) => line,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("The AI closed unexpectedly".into()),
            };
            let m: Value = serde_json::from_str(&line).map_err(|_| "Malformed event")?;
            match (m["id"].as_u64(), m["method"].as_str()) {
                // The app asking WheelAI for anything (a permission, a file) is refused.
                (_, Some(m)) if m != "session/update" => {
                    return Err("Unexpected provider event. Request rejected.".into());
                }
                (None, Some(_)) => {
                    let current = answer
                        .as_ref()
                        .is_some_and(|(sid, _)| m["params"]["sessionId"] == *sid);
                    let text = answer.as_mut().map(|(_, t)| &mut **t);
                    update(&m["params"]["update"], current, text)?
                }
                (Some(n), None) if n == id => {
                    if m["error"].is_object() {
                        let message = m["error"]["message"].as_str().unwrap_or_default();
                        return Err((self.failure)(&message.to_lowercase()));
                    }
                    return Ok(m);
                }
                // A reply to an earlier, cancelled request.
                (Some(n), None) if n < id => {}
                _ => return Err("Unexpected provider event. Request rejected.".into()),
            }
        }
    }
    fn ask(
        &mut self,
        r: &Recipe,
        model: &Model,
        prompt: &str,
        cancel: &AtomicBool,
    ) -> Check<String> {
        let deadline = Instant::now() + Duration::from_secs(60);
        self.prepare(deadline, cancel)?;
        let (sid, made) = self
            .spare
            .take()
            .ok_or(Why::Broken.say("Provider unavailable"))?;
        self.used = Instant::now();
        self.uses += 1;
        match chooser(&made) {
            Some("session/set_config_option") => {
                let mut set = |id: &str, value: &str| {
                    self.call(
                        "session/set_config_option",
                        json!({"sessionId": sid, "configId": id, "value": value}),
                        deadline,
                        cancel,
                        None,
                    )
                };
                set("model", &model.id)?;
                if let Some((option, effort)) = (r.effort)(&model.id) {
                    set(option, effort)?;
                }
            }
            Some(method) => {
                self.call(
                    method,
                    json!({"sessionId": sid, "modelId": model.id}),
                    deadline,
                    cancel,
                    None,
                )?;
            }
            None => return Err(self.unfinished),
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
        (r.forget)(self.home.path(), &sid);
        let result = result?;
        if result["result"]["stopReason"] != "end_turn" {
            return Err(self.unfinished);
        }
        reply(&text)
    }
}
/// One `session/update`. Message text for the current session is collected; bookkeeping is
/// ignored; anything else, such as a tool call or a plan, ends the action.
fn update(u: &Value, current: bool, text: Option<&mut String>) -> Check<()> {
    match u["sessionUpdate"].as_str() {
        Some("agent_message_chunk") if current => {
            if u["content"]["type"] != "text" {
                return Err("Unexpected provider event. Request rejected.".into());
            }
            if let Some(text) = text {
                text.push_str(u["content"]["text"].as_str().unwrap_or_default());
                if text.len() > 262_144 {
                    return Err("Response too long".into());
                }
            }
            Ok(())
        }
        Some(
            "agent_thought_chunk"
            | "usage_update"
            | "session_info_update"
            | "config_option_update"
            | "current_mode_update"
            | "available_commands_update",
        ) => Ok(()),
        // Late chatter from a cancelled session is ignored.
        Some("agent_message_chunk") => Ok(()),
        _ => Err("Unexpected provider event. Request rejected.".into()),
    }
}

/// Runs `f` with this recipe's live warm app, starting one when needed. A failure discards it, so
/// the next action starts clean. Without `keep`, an app started just for `f` ends with it, unless
/// an action is about to need it.
fn with<T>(
    r: &'static Recipe,
    cancel: &AtomicBool,
    keep: bool,
    f: impl FnOnce(&mut Warm) -> Check<T>,
) -> Check<T> {
    let mut slot = lock(r.slot)?;
    if ENDING[r.slot].load(Ordering::Acquire) {
        return Err(CANCELLED);
    }
    let started = !slot.as_mut().is_some_and(Warm::alive);
    if started {
        *slot = None;
        *slot = Some(Warm::start(r, cancel)?);
        reaper(r.slot);
    }
    let warm = slot
        .as_mut()
        .ok_or(Why::Broken.say("Provider unavailable"))?;
    let result = f(warm);
    let spare = started && !keep && !WARMING[r.slot].load(Ordering::Acquire);
    if result.is_err() || spare {
        *slot = None;
    }
    result
}
/// Ends an idle warm app so it does not linger after use. One runs per slot.
fn reaper(slot: usize) {
    if REAPING[slot].swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(move || {
        let _done = Done(&REAPING[slot]);
        loop {
            thread::sleep(REAP);
            let Ok(mut warm) = lock(slot) else { return };
            if !warm.as_mut().is_some_and(Warm::alive) {
                *warm = None;
                return;
            }
        }
    });
}
/// Lowers a flag when its thread ends, however it ends.
struct Done(&'static AtomicBool);
impl Drop for Done {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release)
    }
}

/// The signed-in login and a `session/new` reply listing the models. Leaves the app as it was:
/// warm if an action had it warm, else ended.
pub(crate) fn catalog(r: &'static Recipe, cancel: &AtomicBool) -> Check<(String, Value)> {
    with(r, cancel, false, |w| {
        let deadline = Instant::now() + Duration::from_secs(30);
        w.prepare(deadline, cancel)?;
        let reply = w
            .spare
            .as_ref()
            .map(|(_, r)| r.clone())
            .ok_or(Why::Broken.say("Provider unavailable"))?;
        Ok((w.login.clone(), reply))
    })
}
pub(crate) fn ask(
    r: &'static Recipe,
    model: &Model,
    prompt: &str,
    cancel: &AtomicBool,
) -> Check<String> {
    let answer = with(r, cancel, true, |w| w.ask(r, model, prompt, cancel));
    // The next action's session is made now, while the user reads this one.
    if answer.is_ok() {
        prewarm(r)
    }
    answer
}
/// Starts the app, or makes its next session, in the background, so an action that's about to
/// run doesn't wait for either. Sends nothing to the model.
pub(crate) fn prewarm(r: &'static Recipe) {
    if WARMING[r.slot].swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(move || {
        let _done = Done(&WARMING[r.slot]);
        let cancel = AtomicBool::new(false);
        let _ = with(r, &cancel, true, |w| {
            w.used = Instant::now();
            w.prepare(Instant::now() + Duration::from_secs(30), &cancel)
        });
    });
}
/// Ends every app for good as WheelAI quits, one that's still starting too.
pub fn shutdown() {
    for ending in &ENDING {
        ending.store(true, Ordering::Release)
    }
    let by = Instant::now() + LAST_CALL;
    (0..SLOTS).for_each(|slot| end(slot, by))
}
/// Ends this slot's app once it's free, or gives up at `by`: the app's own thread ends it then.
fn end(slot: usize, by: Instant) {
    loop {
        match WARM[slot].try_lock() {
            Ok(mut warm) => return *warm = None,
            Err(TryLockError::WouldBlock) if Instant::now() < by => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(_) => return,
        }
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
            assert!(session_id(&json!({"result": {"sessionId": bad}})).is_none());
        }
    }
    /// A stand-in for an AI app: a shell script that answers `initialize` and `session/new`.
    #[cfg(unix)]
    static FAKE: Recipe = Recipe {
        slot: 0,
        launch: |_| {
            let script = r#"n=0; while read -r _; do n=$((n+1)); echo "{\"id\":$n,\"result\":{\"sessionId\":\"s$n\"}}"; done"#;
            Ok(Launch {
                path: Arc::new("/bin/sh".into()),
                args: vec!["-c".into(), script.into()],
                env: vec![],
                home: tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?,
                login: "me".into(),
            })
        },
        failure: |_| "failed".into(),
        unfinished: Why::Unfinished.say("unfinished"),
        effort: |_| None,
        forget: |_, _| {},
        uses: 5,
    };
    #[cfg(unix)]
    #[test]
    fn a_check_ends_the_app_it_started_but_not_one_in_use() {
        let cancel = AtomicBool::new(false);
        let running = || lock(FAKE.slot).unwrap().as_mut().is_some_and(Warm::alive);
        assert_eq!(catalog(&FAKE, &cancel).unwrap().0, "me");
        assert!(!running());
        // An app an action keeps warm outlives the checks made meanwhile.
        with(&FAKE, &cancel, true, |_| Ok(())).unwrap();
        assert!(running());
        catalog(&FAKE, &cancel).unwrap();
        assert!(running());
        // Idle for long enough, it no longer counts as warm.
        if let Some(w) = lock(FAKE.slot).unwrap().as_mut() {
            w.used = Instant::now().checked_sub(IDLE).unwrap()
        }
        assert!(!running());
        end(FAKE.slot, Instant::now());
    }
    /// An app that starts, then takes a prompt and says nothing more.
    #[cfg(unix)]
    static MUTE: Recipe = Recipe {
        launch: |_| {
            let script = r#"for n in 1 2; do read -r _; echo "{\"id\":$n,\"result\":{\"sessionId\":\"s$n\"}}"; done; cat > heard"#;
            Ok(Launch {
                path: Arc::new("/bin/sh".into()),
                args: vec!["-c".into(), script.into()],
                env: vec![],
                home: tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?,
                login: "me".into(),
            })
        },
        ..FAKE
    };
    #[cfg(unix)]
    #[test]
    fn a_warm_app_keeps_to_the_time_limit_and_is_told_when_cancelled() {
        let cancel = AtomicBool::new(false);
        let mut warm = Warm::start(&MUTE, &cancel).unwrap();
        let mut prompt = |deadline, cancel: &AtomicBool| {
            let mut text = String::new();
            let said = Some(("s2", &mut text));
            warm.call("session/prompt", json!({}), deadline, cancel, said)
        };
        let soon = Instant::now() + Duration::from_millis(200);
        let late = Err(Why::Late.say("The AI took too long. Try again."));
        assert_eq!(prompt(soon, &cancel), late);
        let start = Instant::now();
        let ended = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(200));
                cancel.store(true, Ordering::Release)
            });
            prompt(start + Duration::from_secs(60), &cancel)
        });
        assert_eq!(ended, Err(CANCELLED));
        assert!(start.elapsed() < Duration::from_secs(5));
        // The app hears which session to stop.
        let heard = warm.home.path().join("heard");
        let told = (0..100).any(|_| {
            thread::sleep(Duration::from_millis(20));
            std::fs::read_to_string(&heard).is_ok_and(|h| {
                h.contains(r#""method":"session/cancel""#) && h.contains(r#""sessionId":"s2""#)
            })
        });
        assert!(told, "the app wasn't told");
    }
    /// Quitting while an app starts, which can take half a minute, waits for neither.
    #[cfg(unix)]
    #[test]
    fn quitting_doesnt_wait_for_an_app_thats_starting() {
        static STUCK: Recipe = Recipe {
            slot: 1,
            launch: |_| {
                let script = "sleep 20".to_string();
                Ok(Launch {
                    path: Arc::new("/bin/sh".into()),
                    args: vec!["-c".into(), script],
                    env: vec![],
                    home: tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?,
                    login: "me".into(),
                })
            },
            ..FAKE
        };
        prewarm(&STUCK);
        while WARM[1].try_lock().is_ok() {
            thread::sleep(Duration::from_millis(1))
        }
        let start = Instant::now();
        ENDING[1].store(true, Ordering::Release);
        end(1, start + Duration::from_secs(10));
        assert!(start.elapsed() < Duration::from_secs(3));
        // And nothing starts it again.
        assert_eq!(catalog(&STUCK, &AtomicBool::new(false)), Err(CANCELLED));
    }
    #[test]
    fn models_are_chosen_the_way_the_app_offers() {
        let config = json!({"result": {"configOptions": [{"id": "model", "options": []}]}});
        assert_eq!(chooser(&config), Some("session/set_config_option"));
        let list = json!({"result": {"models": {"availableModels": [], "currentModelId": "a"}}});
        assert_eq!(chooser(&list), Some("session/set_model"));
        assert_eq!(chooser(&json!({"result": {}})), None);
    }
    #[test]
    fn only_answers_and_bookkeeping_pass() {
        let mut text = String::new();
        let chunk = json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hi"}});
        update(&chunk, true, Some(&mut text)).unwrap();
        assert_eq!(text, "Hi");
        for refused in [
            json!({"sessionUpdate": "tool_call", "toolCallId": "1"}),
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "1"}),
            json!({"sessionUpdate": "plan", "entries": []}),
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "resource_link"}}),
            json!({"sessionUpdate": "something_new"}),
        ] {
            assert!(
                update(&refused, true, Some(&mut text)).is_err(),
                "{refused}"
            );
        }
        update(&json!({"sessionUpdate": "usage_update"}), true, None).unwrap();
    }
}
