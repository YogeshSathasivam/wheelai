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
fn invoke(args: &[&str], input: &str, cancel: &AtomicBool) -> Check<Vec<u8>> {
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let mut command = Command::new(binary()?);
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
    let start = Instant::now();
    loop {
        if !sent || cancel.load(Ordering::Acquire) || start.elapsed() >= Duration::from_secs(30) {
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

pub fn health() -> Check<&'static str> {
    let flag = AtomicBool::new(false);
    let version = invoke(&["--version"], "", &flag)?;
    if version.trim_ascii() != b"codex-cli 0.147.0" {
        return Err("Codex version outside tested range");
    }
    invoke(&["login", "status"], "", &flag).map_err(|_| "Check Codex sign-in")?;
    Ok("Codex 0.147.0 • signed in")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    text: String,
}

fn parse(raw: &[u8]) -> Check<String> {
    let mut result = None;
    let mut complete = false;
    for line in raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        if complete {
            return Err("Trailing provider event");
        }
        let event: Value = serde_json::from_slice(line).map_err(|_| "Malformed event")?;
        match event["type"].as_str() {
            Some("thread.started" | "turn.started") => {}
            Some("turn.completed") => complete = true,
            Some("item.completed")
                if event["item"]["type"] == "agent_message" && result.is_none() =>
            {
                let value = event["item"]["text"].as_str().ok_or("Missing response")?;
                let reply: Reply =
                    serde_json::from_str(value).map_err(|_| "Invalid response format")?;
                result = Some(reply.text)
            }
            _ => return Err("Unexpected provider event. Request rejected."),
        }
    }
    if !complete {
        return Err("Incomplete response");
    }
    result.ok_or("Missing response")
}

/// Only the fixed sample can reach this entry point.
pub fn probe(cancel: &AtomicBool) -> Check<String> {
    practice("rephrase", cancel)
}
pub fn practice(action: &str, cancel: &AtomicBool) -> Check<String> {
    let instruction = match action {
        "translate" | "custom" => return Err(BLOCKED),
        _ => wheelai_core::Preferences::default().instruction(action, "")?,
    };
    health()?;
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
    let answer = parse(&invoke(&args, &prompt.to_string(), cancel)?)?;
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
        probe(&AtomicBool::new(false)).unwrap();
        eprintln!("Sample latency {:?}", start.elapsed())
    }
}
