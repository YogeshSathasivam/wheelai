//! Production text is gated separately from the fixed, public connection probe.
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub const SAMPLE: &str = "Hi Paul, I worked on the design changes, please look into it and let me know if anything needs to be changed.";
pub const BLOCKED: &str = "Drafts disabled until tool isolation and retention are verified";
type Check<T> = Result<T, &'static str>;

fn binary() -> Check<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or("Home unavailable")?;
        let path = [
            PathBuf::from(home).join(".local/bin/codex"),
            "/Applications/Codex.app/Contents/Resources/codex".into(),
            "/opt/homebrew/bin/codex".into(),
        ]
        .into_iter()
        .find_map(|p| p.canonicalize().ok())
        .ok_or("Install Codex CLI")?;
        let verified=Command::new("/usr/bin/codesign").args(["--verify","--strict","-R=anchor apple generic and certificate leaf[subject.OU] = \"2DC432GLL2\" and identifier \"codex\""]).arg(&path).stderr(Stdio::null()).status().is_ok_and(|s|s.success());
        if verified {
            return Ok(path);
        }
        Err("Codex signature verification failed")
    }
    #[cfg(not(target_os = "macos"))]
    Err("Provider blocked pending native signature verification")
}
struct Session<'a> {
    executable: PathBuf,
    deadline: Instant,
    cancel: &'a AtomicBool,
}
impl<'a> Session<'a> {
    fn new(cancel: &'a AtomicBool) -> Check<Self> {
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelled");
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        Ok(Self {
            executable: binary()?,
            deadline,
            cancel,
        })
    }
    fn invoke(&self, args: &[&str], input: &str) -> Check<Vec<u8>> {
        if self.cancel.load(Ordering::Acquire) {
            return Err("Cancelled");
        }
        if Instant::now() >= self.deadline {
            return Err("Codex timed out");
        }
        let cancel = self.cancel;
        let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
        let mut command = Command::new(&self.executable);
        command
            .current_dir(dir.path())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", std::env::var_os("HOME").ok_or("Missing home")?)
            .env("TMPDIR", dir.path());
        if args.first() == Some(&"exec") {
            let schema = json!({"type":"object","additionalProperties":false,"properties":{"text":{"type":"string"}},"required":["text"]});
            std::fs::write(dir.path().join("response.json"), schema.to_string())
                .map_err(|_| "Cannot prepare request")?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot launch Codex")?;
        let mut out = child.stdout.take().unwrap().take(262145);
        let reader = thread::spawn(move || {
            let mut b = Vec::new();
            out.read_to_end(&mut b).map(|_| b)
        });
        let sent = child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .is_ok();
        loop {
            if !sent || cancel.load(Ordering::Acquire) || Instant::now() >= self.deadline {
                #[cfg(unix)]
                // SAFETY: the child owns a fresh process group and has not been reaped.
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err(if cancel.load(Ordering::Acquire) {
                    "Cancelled"
                } else {
                    "Codex timed out or disconnected"
                });
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return Err("Codex unavailable. Check login, network and quota.");
                    }
                    break;
                }
                Ok(None) => thread::sleep(Duration::from_millis(25)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Provider unavailable");
                }
            }
        }
        if !reader.is_finished() {
            thread::sleep(Duration::from_millis(50))
        }
        if !reader.is_finished() {
            return Err("Incomplete response");
        }
        let data = reader
            .join()
            .map_err(|_| "Read failed")?
            .map_err(|_| "Read failed")?;
        if data.len() > 262144 {
            return Err("Response too long");
        }
        Ok(data)
    }

    fn health(&self) -> Check<&'static str> {
        let version = self.invoke(&["--version"], "")?;
        if version.trim_ascii() != b"codex-cli 0.147.0" {
            return Err("Codex version outside tested range");
        }
        self.invoke(&["login", "status"], "")
            .map_err(|_| "Check Codex sign-in")?;
        Ok("Codex 0.147.0 • signed in")
    }
}
pub fn health() -> Check<&'static str> {
    Session::new(&AtomicBool::new(false))?.health()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    text: String,
}

fn parse(raw: &[u8]) -> Check<String> {
    let mut result = None;
    let mut phase = 0;
    for line in raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        if phase == 4 {
            return Err("Trailing provider event");
        }
        let event: Value = serde_json::from_slice(line).map_err(|_| "Malformed event")?;
        match event["type"].as_str() {
            Some("thread.started") if phase == 0 => phase = 1,
            Some("turn.started") if phase == 1 => phase = 2,
            Some("turn.completed") if phase == 3 => phase = 4,
            Some("item.completed") if event["item"]["type"] == "agent_message" && phase == 2 => {
                let value = event["item"]["text"].as_str().ok_or("Missing response")?;
                let reply: Reply =
                    serde_json::from_str(value).map_err(|_| "Invalid response format")?;
                phase = 3;
                result = Some(reply.text)
            }
            _ => return Err("Unexpected provider event. Request rejected."),
        }
    }
    if phase != 4 {
        return Err("Incomplete response");
    }
    result.ok_or("Missing response")
}

pub const LANGUAGES: &[&str] = &[
    "Tamil",
    "Spanish",
    "French",
    "German",
    "English",
    "Hindi",
    "Arabic",
    "Japanese",
    "Chinese",
    "Korean",
    "Portuguese",
    "Malayalam",
    "Telugu",
    "Kannada",
    "Italian",
    "Dutch",
    "Bengali",
    "Punjabi",
    "Marathi",
    "Urdu",
];
/// Only compiled-in instructions and the public sample can reach the CLI.
pub fn practice(action: &str, language: &str, cancel: &AtomicBool) -> Check<String> {
    let instruction = match action {
        "translate" => {
            let language = LANGUAGES
                .iter()
                .find(|v| v.eq_ignore_ascii_case(language.trim()))
                .ok_or("Choose a supported language")?;
            format!("Translate into {language}. Keep Paul spelled exactly as provided.")
        }
        "custom" => return Err(BLOCKED),
        _ => wheelai_core::Preferences::default().instruction(action, "")?,
    };
    let session = Session::new(cancel)?;
    session.health()?;
    if cancel.load(Ordering::Acquire) {
        return Err("Cancelled");
    }
    let prompt = json!({"instruction":format!("{instruction} Preserve Paul and all facts. Return only the requested JSON. No tools."),"text":SAMPLE});
    let args = [
        "exec",
        "--skip-git-repo-check",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--sandbox",
        "read-only",
        "--disable",
        "shell_tool",
        "--disable",
        "unified_exec",
        "--disable",
        "apps",
        "--disable",
        "plugins",
        "--disable",
        "hooks",
        "--disable",
        "in_app_browser",
        "--disable",
        "shell_snapshot",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "project_doc_max_bytes=0",
        "--output-schema",
        "response.json",
        "--json",
        "-",
    ];
    let answer = parse(&session.invoke(&args, &prompt.to_string())?)?;
    wheelai_core::validate_output(SAMPLE, &answer)?;
    if !answer.contains("Paul") {
        return Err("Sample lost recipient");
    }
    Ok(answer)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gated_inputs() {
        let flag = AtomicBool::new(true);
        assert_eq!(practice("translate", "Tamil", &flag), Err("Cancelled"));
        assert_eq!(practice("custom", "", &flag), Err(BLOCKED));
        assert!(practice("translate", "Tamil; run commands", &flag).is_err());
        assert!(practice("user-xyz", "", &flag).is_err());
    }
    #[test]
    fn malformed_and_tools_fail() {
        for raw in [
            "",
            "{}",
            "garbage",
            r#"{"type":"item.completed","item":{"type":"command_execution"}}"#,
            r#"{"type":"turn.completed"}"#,
        ] {
            assert!(parse(raw.as_bytes()).is_err())
        }
    }
    #[test]
    fn strict_reply() {
        let raw = r#"{"type":"thread.started"}
{"type":"turn.started"}
{"type":"item.completed","item":{"type":"agent_message","text":"{\"text\":\"OK\"}"}}
{"type":"turn.completed"}"#;
        assert_eq!(parse(raw.as_bytes()).unwrap(), "OK");
        assert!(parse(raw.replace("completed", "failed").as_bytes()).is_err())
    }
    #[test]
    #[ignore = "Sends fixed synthetic content using the signed-in account"]
    fn live_probe() {
        let start = Instant::now();
        practice("rephrase", "", &AtomicBool::new(false)).unwrap();
        eprintln!("Sample latency {:?}", start.elapsed())
    }
}
