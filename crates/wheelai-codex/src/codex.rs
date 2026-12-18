//! Codex CLI: a signed, version-pinned executable with every feature switched off but request
//! compression and fast mode. Rewrites run `exec` with no user config, rules or project docs,
//! web search off, a read-only sandbox and one exact event sequence. Models, plan and usage come
//! from the app server's `model/list`, `account/read` and `account/rateLimits/read`.
use super::*;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub const VERSION: &str = "codex-cli 0.147.0";
/// Enabled features this build keeps. Every other enabled feature is turned off per request.
const KEEP: [&str; 2] = ["enable_request_compression", "fast_mode"];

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
        .ok_or("Install the Codex CLI")?;
        if signed(&path, "2DC432GLL2", "codex") {
            return Ok(path);
        }
        Err("Codex signature verification failed")
    }
    #[cfg(not(target_os = "macos"))]
    Err("Provider blocked pending native signature verification")
}

struct Provider {
    executable: PathBuf,
    disabled: Vec<String>,
}
/// Verified once per launch; a failure is retried on the next request.
static PROVIDER: Mutex<Option<Arc<Provider>>> = Mutex::new(None);

fn provider(cancel: &AtomicBool) -> Check<Arc<Provider>> {
    if let Some(p) = PROVIDER.lock().map_err(|_| "Provider unavailable")?.clone() {
        return Ok(p);
    }
    let executable = binary()?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let probe = Session::new(&executable, 15, cancel)?;
    let (_, version) = probe.invoke(dir.path(), &["--version"], "")?;
    if version.trim_ascii() != VERSION.as_bytes() {
        return Err("Codex version outside the tested range");
    }
    let (ok, list) = probe.invoke(dir.path(), &["features", "list"], "")?;
    if !ok {
        return Err("Cannot read Codex features");
    }
    let p = Arc::new(Provider {
        disabled: features(&list)?,
        executable,
    });
    *PROVIDER.lock().map_err(|_| "Provider unavailable")? = Some(p.clone());
    Ok(p)
}
/// Names of enabled features to switch off. Fails closed on any line it cannot read.
fn features(raw: &[u8]) -> Check<Vec<String>> {
    let text = std::str::from_utf8(raw).map_err(|_| "Unreadable Codex features")?;
    let mut seen = 0;
    let mut off = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let words: Vec<_> = line.split_whitespace().collect();
        let (name, state) = (words[0], words[words.len() - 1]);
        if words.len() < 3
            || !matches!(state, "true" | "false")
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err("Unexpected Codex features");
        }
        seen += 1;
        if state == "true" && words[1] != "removed" && !KEEP.contains(&name) {
            off.push(name.to_string())
        }
    }
    if seen < 10 {
        return Err("Unexpected Codex features");
    }
    Ok(off)
}
pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let p = provider(cancel)?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let mut args = vec!["app-server"];
    for f in &p.disabled {
        args.extend(["--disable", f.as_str()])
    }
    let requests = [
        json!({"id": 0, "method": "initialize", "params": {"clientInfo": {"name": "wheelai", "title": "WheelAI", "version": env!("CARGO_PKG_VERSION")}, "capabilities": null}}),
        json!({"method": "initialized"}),
        json!({"id": 1, "method": "account/read", "params": {}}),
        json!({"id": 2, "method": "model/list", "params": {}}),
        json!({"id": 3, "method": "account/rateLimits/read", "params": null}),
    ];
    let r = Session::new(&p.executable, 20, cancel)?.converse(
        dir.path(),
        &args,
        &requests,
        &[1, 2, 3],
    )?;
    catalog(&r[0], &r[1], &r[2])
}
/// The account from the app server's replies. Fails closed on a missing sign-in or catalog.
fn catalog(account: &Value, models: &Value, limits: &Value) -> Check<Account> {
    let who = &account["result"]["account"];
    let label = match who["type"].as_str() {
        Some("chatgpt") => {
            let plan = who["planType"].as_str().unwrap_or("account");
            let mut c = plan.chars();
            let plan: String = c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
            format!("ChatGPT {plan}")
        }
        Some("apiKey") => "API key".into(),
        Some(_) => "Signed in".into(),
        None => return Err("Sign in to Codex"),
    };
    let models: Vec<Model> = models["result"]["data"]
        .as_array()
        .ok_or("Cannot read Codex models")?
        .iter()
        .filter(|m| m["hidden"] == false)
        .filter_map(|m| {
            let id = m["id"].as_str().filter(|id| model_id(id))?;
            Some(Model {
                id: id.into(),
                name: m["displayName"].as_str().unwrap_or(id).into(),
                detail: m["description"].as_str().unwrap_or_default().into(),
                cost: cost(id),
                efforts: m["supportedReasoningEfforts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e["reasoningEffort"].as_str().map(Into::into))
                    .collect(),
            })
        })
        .collect();
    if models.is_empty() {
        return Err("No Codex models available");
    }
    let primary = &limits["result"]["rateLimits"]["primary"];
    let usage = primary["usedPercent"].as_f64().map(|u| Usage {
        used: u.clamp(0., 100.) as u8,
        resets_at: primary["resetsAt"].as_u64(),
    });
    Ok(Account {
        label,
        models,
        usage,
    })
}

pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let p = provider(cancel)?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let (ok, _) = Session::new(&p.executable, 300, cancel)?.invoke(dir.path(), &["login"], "")?;
    ok.then_some(()).ok_or("Codex sign-in did not finish")
}

/// Codex's own failure, in words for the user. The raw message is never shown or logged.
fn failure(event: &Value) -> &'static str {
    let message = event["message"]
        .as_str()
        .or(event["error"]["message"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    if message.contains("usage limit") {
        "Codex usage limit reached. Try again later."
    } else if message.contains("log in") || message.contains("auth") || message.contains("401") {
        "Sign in to Codex to continue"
    } else if message.contains("network") || message.contains("stream") {
        "Codex is unreachable. Check your connection."
    } else {
        "Codex could not finish. Try again."
    }
}
fn parse(raw: &[u8]) -> Check<String> {
    let mut result = None;
    let mut phase = 0;
    for line in raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        if phase == 4 {
            return Err("Trailing provider event");
        }
        let event: Value = serde_json::from_slice(line).map_err(|_| "Malformed event")?;
        let item = &event["item"];
        match event["type"].as_str() {
            Some("thread.started") if phase == 0 => phase = 1,
            // Start-up notices, such as a disabled feature, arrive before the turn.
            Some("item.completed") if phase == 1 && item["type"] == "error" => {}
            Some("turn.started") if phase == 1 => phase = 2,
            Some("turn.completed") if phase == 3 => phase = 4,
            Some("item.completed") if item["type"] == "agent_message" && phase == 2 => {
                let value = item["text"].as_str().ok_or("Missing response")?;
                phase = 3;
                result = Some(reply(value)?)
            }
            Some("error" | "turn.failed") => return Err(failure(&event)),
            _ => return Err("Unexpected provider event. Request rejected."),
        }
    }
    if phase != 4 {
        return Err("Incomplete response");
    }
    result.ok_or("Missing response")
}

pub fn rewrite(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    let p = provider(cancel)?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let schema = json!({"type":"object","additionalProperties":false,"properties":{"text":{"type":"string"}},"required":["text"]});
    std::fs::write(dir.path().join("response.json"), schema.to_string())
        .map_err(|_| "Cannot prepare request")?;
    let effort = ["low", "minimal", "medium"]
        .into_iter()
        .find(|e| model.efforts.is_empty() || model.efforts.iter().any(|m| m == e))
        .unwrap_or("medium");
    let chosen = format!("model=\"{}\"", model.id);
    let effort = format!("model_reasoning_effort=\"{effort}\"");
    let mut args = vec![
        "exec",
        "--skip-git-repo-check",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--sandbox",
        "read-only",
    ];
    for f in &p.disabled {
        args.extend(["--disable", f.as_str()])
    }
    args.extend([
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "project_doc_max_bytes=0",
        "-c",
        &chosen,
        "-c",
        &effort,
        "--output-schema",
        "response.json",
        "--json",
        "-",
    ]);
    let (_, raw) = Session::new(&p.executable, 45, cancel)?.invoke(dir.path(), &args, prompt)?;
    parse(&raw)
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
        let tool = r#"{"type":"thread.started"}
{"type":"turn.started"}
{"type":"item.completed","item":{"type":"command_execution"}}"#;
        assert!(parse(tool.as_bytes()).is_err());
    }
    #[test]
    fn strict_reply() {
        let raw = r#"{"type":"thread.started"}
{"type":"item.completed","item":{"type":"error","message":"notice"}}
{"type":"turn.started"}
{"type":"item.completed","item":{"type":"agent_message","text":"{\"text\":\"OK\"}"}}
{"type":"turn.completed"}"#;
        assert_eq!(parse(raw.as_bytes()).unwrap(), "OK");
        assert!(parse(raw.replace("completed", "failed").as_bytes()).is_err());
        let limit = r#"{"type":"thread.started"}
{"type":"turn.started"}
{"type":"error","message":"You've hit your usage limit."}"#;
        assert_eq!(
            parse(limit.as_bytes()),
            Err("Codex usage limit reached. Try again later.")
        );
    }
    #[test]
    fn feature_list() {
        let raw = b"apps  stable  true\nshell_tool stable true\nfast_mode stable true\nold removed true\nx under development false\na stable false\nb stable false\nc stable false\nd stable false\ne stable false\n";
        assert_eq!(features(raw).unwrap(), ["apps", "shell_tool"]);
        assert!(features(b"apps stable maybe\n").is_err());
        assert!(features(b"").is_err());
    }
    #[test]
    fn account_catalog() {
        let who = json!({"result": {"account": {"type": "chatgpt", "planType": "plus"}}});
        let models = json!({"result": {"data": [
            {"id": "gpt-6.3-astra", "displayName": "GPT-6.3-Astra", "description": "Capable", "hidden": false, "supportedReasoningEfforts": [{"reasoningEffort": "low"}]},
            {"id": "gpt-reserve", "displayName": "Hidden", "description": "", "hidden": true},
            {"id": "Bad Id", "displayName": "Bad", "description": "", "hidden": false},
            {"id": "gpt-6-luna", "displayName": "GPT-6-Luna", "description": "Fast", "hidden": false}
        ]}});
        let limits =
            json!({"result": {"rateLimits": {"primary": {"usedPercent": 34.4, "resetsAt": 100}}}});
        let a = catalog(&who, &models, &limits).unwrap();
        assert_eq!(a.label, "ChatGPT Plus");
        let ids: Vec<_> = a.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gpt-6.3-astra", "gpt-6-luna"]);
        assert_eq!(cheapest(&a.models).unwrap().id, "gpt-6-luna");
        assert_eq!(
            a.usage,
            Some(Usage {
                used: 34,
                resets_at: Some(100)
            })
        );
        let out = json!({"result": {"account": null}});
        assert_eq!(catalog(&out, &models, &limits), Err("Sign in to Codex"));
    }
}
