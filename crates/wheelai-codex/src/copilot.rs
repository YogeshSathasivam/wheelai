//! GitHub Copilot CLI: a GitHub-signed executable run with no tools, no MCP servers, no custom
//! instructions, no telemetry, no session sync and no auto-update.
//!
//! Every run gets a throwaway Copilot home holding only which GitHub user is signed in (never a
//! token: the CLI reads its own from the system credential store), so the user's Copilot config,
//! plugins and history stay out, and the prompt Copilot records in its session files is deleted
//! with the home when the run ends. Models come from the Agent Client Protocol's `session/new`.
use super::*;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tempfile::TempDir;

/// The release line this build was tested against.
const TESTED: &str = "GitHub Copilot CLI 1.0.";
/// Flags every Copilot run takes.
const ISOLATION: [&str; 5] = [
    "--no-auto-update",
    "--disable-builtin-mcps",
    "--no-custom-instructions",
    "--log-level",
    "none",
];

fn binary() -> Check<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or("Home unavailable")?;
        let path = [
            PathBuf::from(home).join(".local/bin/copilot"),
            "/opt/homebrew/bin/copilot".into(),
            "/usr/local/bin/copilot".into(),
        ]
        .into_iter()
        .find_map(|p| p.canonicalize().ok())
        .ok_or("Install the GitHub Copilot CLI")?;
        if signed(&path, "VEKTX9H2N7", "copilot") {
            return Ok(path);
        }
        Err("Copilot signature verification failed")
    }
    #[cfg(not(target_os = "macos"))]
    Err("Provider blocked pending native signature verification")
}
/// Verified once per launch; a failure is retried on the next request.
static EXECUTABLE: Mutex<Option<Arc<PathBuf>>> = Mutex::new(None);

fn executable(cancel: &AtomicBool) -> Check<Arc<PathBuf>> {
    if let Some(p) = EXECUTABLE
        .lock()
        .map_err(|_| "Provider unavailable")?
        .clone()
    {
        return Ok(p);
    }
    let path = binary()?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let (_, version) = session(&path, 15, cancel, dir.path())?.invoke(
        dir.path(),
        &["--version", "--no-auto-update"],
        "",
    )?;
    if !version.starts_with(TESTED.as_bytes()) {
        return Err("Copilot version outside the tested range");
    }
    let p = Arc::new(path);
    *EXECUTABLE.lock().map_err(|_| "Provider unavailable")? = Some(p.clone());
    Ok(p)
}
fn session<'a>(
    path: &'a Path,
    seconds: u64,
    cancel: &'a AtomicBool,
    home: &Path,
) -> Check<Session<'a>> {
    Ok(Session::new(path, seconds, cancel)?
        .env("COPILOT_HOME", home)
        .env("COPILOT_AUTO_UPDATE", "false"))
}

/// The signed-in GitHub users from Copilot's own config, as `(config, login)`. Only the host and
/// login of each user are kept; anything unexpected fails closed.
fn identity(raw: &str) -> Check<(String, String)> {
    let text: String = raw
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let config: Value = serde_json::from_str(&text).map_err(|_| "Sign in to Copilot")?;
    let user = |u: &Value, kind: bool| -> Option<Value> {
        let safe = |s: &str| {
            !s.is_empty()
                && s.len() <= 128
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
        };
        let host = u["host"].as_str().filter(|s| safe(s))?;
        let login = u["login"].as_str().filter(|s| safe(s))?;
        let mut v = json!({"host": host, "login": login});
        if kind {
            v["kind"] = json!(u["kind"].as_str().filter(|s| safe(s))?);
        }
        Some(v)
    };
    let last = user(&config["lastLoggedInUser"], false).ok_or("Sign in to Copilot")?;
    let users: Vec<Value> = config["loggedInUsers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|u| user(u, true))
        .collect();
    let login = last["login"].as_str().unwrap_or_default().to_string();
    let config = json!({"lastLoggedInUser": last, "loggedInUsers": users});
    Ok((config.to_string(), login))
}
/// A throwaway Copilot home for one run, and the signed-in login.
fn home() -> Check<(TempDir, String)> {
    let path = PathBuf::from(std::env::var_os("HOME").ok_or("Home unavailable")?)
        .join(".copilot/config.json");
    let mut raw = String::new();
    std::fs::File::open(path)
        .map_err(|_| "Sign in to Copilot")?
        .take(1 << 20)
        .read_to_string(&mut raw)
        .map_err(|_| "Sign in to Copilot")?;
    let (config, login) = identity(&raw)?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    std::fs::write(dir.path().join("config.json"), config).map_err(|_| "Cannot prepare request")?;
    Ok((dir, login))
}

pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let path = executable(cancel)?;
    let (dir, login) = home()?;
    let cwd = dir.path().to_string_lossy();
    let requests = [
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {}}}),
        json!({"jsonrpc": "2.0", "id": 1, "method": "session/new", "params": {"cwd": cwd, "mcpServers": []}}),
    ];
    let mut args = vec!["--acp"];
    args.extend(ISOLATION);
    let r = session(&path, 30, cancel, dir.path())?.converse(dir.path(), &args, &requests, &[1])?;
    catalog(&r[0], login)
}
/// The models in a `session/new` reply. Copilot offers none until someone is signed in.
fn catalog(reply: &Value, login: String) -> Check<Account> {
    let options = reply["result"]["configOptions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"] == "model")
        .ok_or("Sign in to Copilot")?;
    let mut models: Vec<Model> = vec![];
    for o in options["options"].as_array().into_iter().flatten() {
        let Some(id) = o["value"]
            .as_str()
            .filter(|id| model_id(id) && *id != "auto")
        else {
            continue;
        };
        if models.iter().any(|m| m.id == id) {
            continue;
        }
        let meta = &o["_meta"];
        let multiplier: f64 = meta["copilotUsage"]
            .as_str()
            .and_then(|u| u.trim_end_matches('x').parse().ok())
            .unwrap_or(1.);
        let price = match meta["copilotPriceCategory"].as_str() {
            Some("low") => 0,
            Some("medium") => 1,
            Some("high") => 2,
            Some("very_high") => 3,
            _ => cost(id),
        };
        models.push(Model {
            id: id.into(),
            name: o["name"].as_str().unwrap_or(id).into(),
            detail: o["description"].as_str().unwrap_or_default().into(),
            cost: if multiplier > 1. { 3 } else { price },
            efforts: vec![],
        })
    }
    if models.is_empty() {
        return Err("No Copilot models available");
    }
    Ok(Account {
        label: login,
        models,
        usage: None,
    })
}

pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let path = binary()?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let (ok, _) = Session::new(&path, 300, cancel)?
        .env("COPILOT_AUTO_UPDATE", "false")
        .invoke(dir.path(), &["login", "--web-flow"], "")?;
    ok.then_some(()).ok_or("Copilot sign-in did not finish")
}

/// Copilot's own failure, in words for the user. The raw message is never shown or logged.
fn failure(event: &Value) -> &'static str {
    let message = event["data"]["message"]
        .as_str()
        .or(event["data"]["error"].as_str())
        .or(event["data"]["errorType"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    if ["rate limit", "quota", "premium", "limit reached"]
        .iter()
        .any(|w| message.contains(w))
    {
        "Copilot limit reached. Try again later."
    } else if ["auth", "log in", "login", "401", "403"]
        .iter()
        .any(|w| message.contains(w))
    {
        "Sign in to Copilot to continue"
    } else if message.contains("network") || message.contains("connect") {
        "Copilot is unreachable. Check your connection."
    } else {
        "Copilot could not finish. Try again."
    }
}
/// The final answer from Copilot's JSON event stream. Any tool, permission or subagent event,
/// any tool request and any unreadable line rejects the reply.
fn events(raw: &[u8], ok: bool) -> Check<String> {
    let mut answer = None;
    let mut finished = false;
    for line in raw
        .split(|b| *b == b'\n')
        .filter(|l| !l.trim_ascii().is_empty())
    {
        let event: Value = serde_json::from_slice(line).map_err(|_| "Malformed event")?;
        let kind = event["type"].as_str().ok_or("Malformed event")?;
        let data = &event["data"];
        if ["tool.", "permission.", "subagent.", "skill.", "hook."]
            .iter()
            .any(|p| kind.starts_with(p))
        {
            return Err("Unexpected provider event. Request rejected.");
        }
        if kind == "error" || kind.ends_with(".error") {
            return Err(failure(&event));
        }
        match kind {
            "assistant.message" => {
                if data["toolRequests"]
                    .as_array()
                    .is_some_and(|t| !t.is_empty())
                {
                    return Err("Unexpected provider event. Request rejected.");
                }
                // GPT models label their answer `final_answer` and may send `commentary` first;
                // Claude and other families send one unlabeled answer.
                if data["phase"].is_null() || data["phase"] == "final_answer" {
                    if answer.is_some() {
                        return Err("Unexpected provider event. Request rejected.");
                    }
                    answer = Some(reply(data["content"].as_str().ok_or("Missing response")?)?)
                }
            }
            "result" => {
                if event["exitCode"] != 0 {
                    return Err("Copilot could not finish. Try again.");
                }
                finished = true
            }
            _ => {}
        }
    }
    if !ok || !finished {
        return Err("Copilot could not finish. Try again.");
    }
    answer.ok_or("Missing response")
}

pub fn rewrite(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    let path = executable(cancel)?;
    let (dir, _) = home()?;
    let mut args = vec!["--output-format", "json", "--model", model.id.as_str()];
    // Every GPT model takes a low effort; other families keep their default.
    if model.id.starts_with("gpt-") {
        args.extend(["--reasoning-effort", "low"])
    }
    args.extend([
        "--no-ask-user",
        "--disable-client-telemetry",
        "--sync-session=off",
        "--stream",
        "off",
        "--disallow-temp-dir",
    ]);
    args.extend(ISOLATION);
    // Last, with no names: the model gets no tools at all.
    args.push("--available-tools");
    let (ok, raw) = session(&path, 60, cancel, dir.path())?.invoke(dir.path(), &args, prompt)?;
    events(&raw, ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_keeps_only_users() {
        let raw = r#"{
  // comment
  "firstLaunchAt": "x",
  "lastLoggedInUser": {"host": "https://github.com", "login": "octo-cat", "token": "secret"},
  "loggedInUsers": [{"host": "https://github.com", "login": "octo-cat", "kind": "oauth"}],
  "trustedFolders": ["/tmp"]
}"#;
        let (config, login) = identity(raw).unwrap();
        assert_eq!(login, "octo-cat");
        assert!(!config.contains("secret") && !config.contains("trustedFolders"));
        assert!(identity(r#"{"lastLoggedInUser": {"host": "h", "login": "a b"}}"#).is_err());
        assert!(identity("{}").is_err());
    }
    #[test]
    fn model_catalog() {
        let reply = json!({"result": {"configOptions": [
            {"id": "mode", "options": []},
            {"id": "model", "options": [
                {"value": "auto", "name": "Auto"},
                {"value": "claude-opus-5.5", "name": "Claude Opus 5.5", "description": "Powerful", "_meta": {"copilotUsage": "15x", "copilotPriceCategory": "high"}},
                {"value": "gpt-6.1-terra", "name": "GPT-6.1 Terra", "_meta": {"copilotUsage": "1x", "copilotPriceCategory": "low"}},
                {"value": "gpt-6-luna", "name": "GPT-6 Luna", "_meta": {"copilotUsage": "1x", "copilotPriceCategory": "low"}}
            ]}
        ]}});
        let a = catalog(&reply, "octo".into()).unwrap();
        assert_eq!(a.models.len(), 3);
        assert_eq!(a.models[0].cost, 3);
        assert_eq!(cheapest(&a.models).unwrap().id, "gpt-6-luna");
        let signed_out = json!({"result": {"configOptions": [{"id": "mode", "options": []}]}});
        assert_eq!(
            catalog(&signed_out, String::new()),
            Err("Sign in to Copilot")
        );
    }
    #[test]
    fn event_stream() {
        let good = r#"{"type":"session.start","data":{}}
{"type":"assistant.message","data":{"content":"{\"text\":\"He and I went.\"}","toolRequests":[],"phase":"final_answer"}}
{"type":"result","exitCode":0}"#;
        assert_eq!(events(good.as_bytes(), true).unwrap(), "He and I went.");
        assert!(events(good.as_bytes(), false).is_err());
        let tool = good.replace(
            r#""toolRequests":[]"#,
            r#""toolRequests":[{"name":"bash"}]"#,
        );
        assert!(events(tool.as_bytes(), true).is_err());
        let started = format!("{good}\n{{\"type\":\"tool.execution_start\",\"data\":{{}}}}");
        assert!(events(started.as_bytes(), true).is_err());
        let limit = r#"{"type":"session.error","data":{"message":"Rate limit exceeded"}}"#;
        assert_eq!(
            events(limit.as_bytes(), true),
            Err("Copilot limit reached. Try again later.")
        );
        // Claude models send no phase.
        let claude = good.replace(r#","phase":"final_answer""#, "");
        assert_eq!(events(claude.as_bytes(), true).unwrap(), "He and I went.");
        let commentary = good.replace("final_answer", "commentary");
        assert!(events(commentary.as_bytes(), true).is_err());
        let twice = good.replace(
            "\n{\"type\":\"result\"",
            &format!(
                "\n{}\n{{\"type\":\"result\"",
                claude.lines().nth(1).unwrap()
            ),
        );
        assert!(events(twice.as_bytes(), true).is_err());
        assert!(events(b"not json", true).is_err());
        assert!(events(br#"{"type":"result","exitCode":0}"#, true).is_err());
    }
}
