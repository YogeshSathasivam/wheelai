//! Codex CLI: OpenAI's signed executable, whatever its version, with every feature switched off
//! but request compression and fast mode. Rewrites run `exec` with no user config, rules or
//! project docs, web search off and a read-only sandbox, and the reply must be one final answer
//! with no tool use. Models, plan and usage come from the app server's `model/list`,
//! `account/read` and `account/rateLimits/read`.
use super::*;
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

/// Enabled features this build keeps. Every other enabled feature is turned off per request.
const KEEP: [&str; 2] = ["enable_request_compression", "fast_mode"];
/// On Windows, Codex's MXC sandbox, chosen by config rather than the `prefer_mxc` feature, so
/// switching features off can't weaken it. An explicit choice fails rather than falls back where
/// MXC is missing or blocked, and releases that predate it refuse the setting.
#[cfg(windows)]
const SANDBOX: [&str; 2] = ["-c", "windows.sandbox=\"mxc\""];
#[cfg(not(windows))]
const SANDBOX: [&str; 0] = [];

/// Codex's app. On Windows: OpenAI's installer, then WinGet's link to its portable package.
const APP: app::App = app::App {
    places: if cfg!(windows) {
        &[
            r"%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe",
            r"%LOCALAPPDATA%\Microsoft\WinGet\Links\codex.exe",
        ]
    } else {
        &[
            "~/.local/bin/codex",
            "/Applications/Codex.app/Contents/Resources/codex",
            "/opt/homebrew/bin/codex",
            "/usr/local/bin/codex",
        ]
    },
    maker: app::Maker {
        team: "2DC432GLL2",
        identifier: Some("codex"),
        publisher: "OpenAI OpCo, LLC",
    },
    missing: Why::Missing.say("Install the Codex CLI"),
    unsigned: Why::Unsigned.say("Codex signature verification failed"),
};
/// The Codex on this computer, not checked yet.
fn installed() -> Check<app::Build> {
    #[cfg(windows)]
    if !crate::win::mxc() {
        return Err(Why::Broken.say("Codex needs Windows 11 24H2 or later"));
    }
    APP.find()
}

struct Provider {
    executable: PathBuf,
    disabled: Vec<String>,
}
static PROVIDER: app::Checked<Provider> = app::Checked::new();

fn provider(cancel: &AtomicBool) -> Check<Arc<Provider>> {
    PROVIDER.get(installed()?, |path| check(path, cancel))
}
/// Checks a build's signature and reads the features to switch off in it.
fn check(executable: &Path, cancel: &AtomicBool) -> Check<Provider> {
    APP.genuine(executable)?;
    let dir = scratch()?;
    // Any release runs: what keeps it safe is reading its own feature list and switching off
    // everything enabled, so a feature added later is off too.
    let probe = Session::new(executable, 15, cancel)?;
    let (ok, list) = probe.invoke(
        dir.path(),
        &[&SANDBOX[..], &["features", "list"]].concat(),
        "",
    )?;
    if !ok {
        return Err(if cfg!(windows) {
            Why::Outdated.say("Update Codex to use its Windows sandbox")
        } else {
            Why::Broken.say("Cannot read Codex features")
        });
    }
    Ok(Provider {
        disabled: features(&list)?,
        executable: executable.into(),
    })
}
/// Names of enabled features to switch off. Fails closed on any line it cannot read.
fn features(raw: &[u8]) -> Check<Vec<String>> {
    let text =
        std::str::from_utf8(raw).map_err(|_| Why::Broken.say("Unreadable Codex features"))?;
    let mut seen = 0;
    let mut off = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let words: Vec<_> = line.split_whitespace().collect();
        let (name, state) = (words[0], words[words.len() - 1]);
        if words.len() < 3
            || !matches!(state, "true" | "false")
            || !name
                .chars()
                // Newer releases name sub-features with a dot (`guardianv3.shadow_enabled`).
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.'))
        {
            return Err(Why::Broken.say("Unexpected Codex features"));
        }
        seen += 1;
        if state == "true" && words[1] != "removed" && !KEEP.contains(&name) {
            off.push(name.to_string())
        }
    }
    if seen < 10 {
        return Err(Why::Broken.say("Unexpected Codex features"));
    }
    Ok(off)
}
pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let p = provider(cancel)?;
    let dir = scratch()?;
    let mut args = SANDBOX.to_vec();
    args.push("app-server");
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
        None => return Err(Why::SignedOut.say("Sign in to Codex")),
    };
    let mut models: Vec<Model> = models["result"]["data"]
        .as_array()
        .ok_or(Why::Broken.say("Cannot read Codex models"))?
        .iter()
        .filter(|m| m["hidden"] == false)
        .filter_map(|m| {
            let id = m["id"].as_str().filter(|id| model_id(id))?;
            Some(Model {
                id: id.into(),
                name: m["displayName"].as_str().unwrap_or(id).into(),
                detail: m["description"].as_str().unwrap_or_default().into(),
                cost: level(price(id)),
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
        return Err(Why::Broken.say("No Codex models available"));
    }
    models.sort_by(|a, b| price(&a.id).total_cmp(&price(&b.id)));
    let rate = &limits["result"]["rateLimits"];
    let window = |w: &Value| {
        w["usedPercent"].as_f64().map(|u| Usage {
            used: u.clamp(0., 100.) as u8,
            resets_at: w["resetsAt"].as_u64(),
            window: w["windowDurationMins"].as_u64(),
        })
    };
    // The five-hour and weekly windows: whichever is closer to used up is what's left.
    let usage = [window(&rate["primary"]), window(&rate["secondary"])]
        .into_iter()
        .flatten()
        .max_by_key(|u| (u.used, u.resets_at));
    Ok(Account {
        label,
        models,
        usage,
    })
}

pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let p = provider(cancel)?;
    app::sign_in(
        Session::new(&p.executable, 300, cancel)?,
        &[&SANDBOX[..], &["login"]].concat(),
        Why::Broken.say("Codex sign-in did not finish"),
    )
}

/// What Codex says when OpenAI is limiting requests or has no room for one.
const BUSY: [&str; 6] = [
    "429",
    "too many requests",
    "at capacity",
    "high demand",
    "overloaded",
    "503",
];
/// Codex's own failure, in words for the user. The raw message is never shown or logged.
fn failure(event: &Value) -> Fault {
    let message = event["message"]
        .as_str()
        .or(event["error"]["message"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    if message.contains("usage limit") {
        Why::Limit.say("Codex usage limit reached. Try again later.")
    } else if BUSY.iter().any(|b| message.contains(b)) {
        Why::Busy.say("Codex is busy. Wait a minute, then try again.")
    } else if message.contains("log in") || message.contains("auth") || message.contains("401") {
        Why::SignedOut.say("Sign in to Codex to continue")
    } else if message.contains("network") || message.contains("stream") {
        Why::Unreachable.say("Codex is unreachable. Check your connection.")
    } else {
        Why::Unfinished.say("Codex could not finish. Try again.")
    }
}
fn parse(raw: &[u8]) -> Check<String> {
    let mut result = None;
    let mut phase = 0;
    for line in raw.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        if phase == 4 {
            return Err("Trailing provider event".into());
        }
        let event: Value = serde_json::from_slice(line).map_err(|_| "Malformed event")?;
        let item = &event["item"];
        let kind = item["type"].as_str();
        let item_event = matches!(
            event["type"].as_str(),
            Some("item.started" | "item.updated" | "item.completed")
        );
        match event["type"].as_str() {
            Some("thread.started") if phase == 0 => phase = 1,
            // Notices, such as a disabled feature, which newer releases label as warnings.
            Some("item.completed") if matches!(phase, 1 | 2) && kind == Some("error") => {}
            Some("turn.started") if phase == 1 => phase = 2,
            Some("turn.completed") if phase == 3 => phase = 4,
            // Newer releases stream the model's reasoning and the message as it's written, and
            // may add commentary before the final answer. None of it is the reply or a tool.
            _ if phase == 2 && item_event && kind == Some("reasoning") => {}
            _ if phase == 2
                && item_event
                && kind == Some("agent_message")
                && (event["type"] != "item.completed" || item["phase"] == "commentary") => {}
            // The reply: a message with no phase (older releases) or the final answer.
            Some("item.completed")
                if phase == 2
                    && kind == Some("agent_message")
                    && item.get("phase").is_none_or(|p| *p == "final_answer") =>
            {
                let value = item["text"].as_str().ok_or("Missing response")?;
                phase = 3;
                result = Some(reply(value)?)
            }
            Some("error" | "turn.failed") => return Err(failure(&event)),
            _ => return Err("Unexpected provider event. Request rejected.".into()),
        }
    }
    if phase != 4 {
        return Err("Incomplete response".into());
    }
    result.ok_or("Missing response".into())
}

/// How hard a model should think about a rewrite: as little as it allows, though `low` reads
/// better than `minimal`.
pub fn effort(model: &Model) -> Option<&'static str> {
    ["low", "minimal", "medium"]
        .into_iter()
        .find(|e| model.efforts.is_empty() || model.efforts.iter().any(|m| m == e))
}
pub fn rewrite(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    let p = provider(cancel)?;
    let dir = scratch()?;
    let schema = json!({"type":"object","additionalProperties":false,"properties":{"text":{"type":"string"}},"required":["text"]});
    std::fs::write(dir.path().join("response.json"), schema.to_string())
        .map_err(|_| "Cannot prepare request")?;
    let effort = effort(model).unwrap_or("medium");
    let chosen = format!("model=\"{}\"", model.id);
    let effort = format!("model_reasoning_effort=\"{effort}\"");
    let mut args = SANDBOX.to_vec();
    args.extend([
        "exec",
        "--skip-git-repo-check",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--sandbox",
        "read-only",
    ]);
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
    ]);
    args.extend(["--output-schema", "response.json", "--json", "-"]);
    let raw = Session::new(&p.executable, 45, cancel)?.ask(dir, &args, prompt, ended)?;
    parse(&raw)
}
/// Whether this line ends the turn, after which Codex only closes.
fn ended(line: &str) -> bool {
    serde_json::from_str::<Value>(line)
        .is_ok_and(|e| matches!(e["type"].as_str(), Some("turn.completed" | "turn.failed")))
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
        // Newer releases: a warning-severity notice, reasoning, a streamed message and
        // commentary before the final answer.
        let newer = r#"{"type":"thread.started","thread_id":"t"}
{"type":"item.completed","item":{"type":"error","message":"notice","severity":"warning"}}
{"type":"turn.started"}
{"type":"item.started","item":{"type":"reasoning","text":""}}
{"type":"item.completed","item":{"type":"reasoning","text":"thinking"}}
{"type":"item.completed","item":{"type":"error","message":"notice","severity":"warning"}}
{"type":"item.completed","item":{"type":"agent_message","phase":"commentary","text":"working"}}
{"type":"item.started","item":{"type":"agent_message","phase":"final_answer","text":""}}
{"type":"item.updated","item":{"type":"agent_message","phase":"final_answer","text":"{\"te"}}
{"type":"item.completed","item":{"type":"agent_message","phase":"final_answer","text":"{\"text\":\"OK\"}"}}
{"type":"turn.completed","usage":{}}"#;
        assert_eq!(parse(newer.as_bytes()).unwrap(), "OK");
        // Tools fail at any point, as does a phase that isn't the answer or commentary, and a
        // second answer.
        for bad in [
            r#"{"type":"item.started","item":{"type":"command_execution"}}"#,
            r#"{"type":"item.completed","item":{"type":"web_search"}}"#,
            r#"{"type":"item.completed","item":{"type":"file_change"}}"#,
            r#"{"type":"item.completed","item":{"type":"mcp_tool_call"}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","phase":1,"text":"{\"text\":\"OK\"}"}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","phase":null,"text":"{\"text\":\"OK\"}"}}"#,
        ] {
            let tampered = newer.replace(
                r#"{"type":"item.completed","item":{"type":"reasoning","text":"thinking"}}"#,
                bad,
            );
            assert!(parse(tampered.as_bytes()).is_err(), "{bad}");
        }
        let twice = newer.replace(
            r#"{"type":"turn.completed","usage":{}}"#,
            concat!(
                r#"{"type":"item.completed","item":{"type":"agent_message","text":"{\"text\":\"NO\"}"}}"#,
                "\n",
                r#"{"type":"turn.completed"}"#
            ),
        );
        assert!(parse(twice.as_bytes()).is_err());
        assert!(parse(raw.replace("completed", "failed").as_bytes()).is_err());
        let limit = r#"{"type":"thread.started"}
{"type":"turn.started"}
{"type":"error","message":"You've hit your usage limit."}"#;
        assert_eq!(
            parse(limit.as_bytes()),
            Err(Why::Limit.say("Codex usage limit reached. Try again later."))
        );
        let busy = limit.replace(
            "You've hit your usage limit.",
            "exceeded retry limit, last status: 429 Too Many Requests",
        );
        assert_eq!(
            parse(busy.as_bytes()),
            Err(Why::Busy.say("Codex is busy. Wait a minute, then try again."))
        );
    }
    #[test]
    fn feature_list() {
        let raw = b"apps  stable  true\nshell_tool stable true\nfast_mode stable true\nold removed true\nx under development false\na stable false\nb stable false\nc stable false\nd stable false\ne stable false\n";
        assert_eq!(features(raw).unwrap(), ["apps", "shell_tool"]);
        assert!(features(b"apps stable maybe\n").is_err());
        let dotted = [
            &raw[..],
            b"guardianv3.shadow_enabled under development true\n",
        ]
        .concat();
        assert_eq!(
            features(&dotted).unwrap(),
            ["apps", "shell_tool", "guardianv3.shadow_enabled"]
        );
        assert!(features(b"Bad-Name stable true\n").is_err());
        assert!(features(b"").is_err());
    }
    #[test]
    fn whats_left_names_its_limit() {
        let left = |window| {
            let used = 54;
            Usage {
                used,
                resets_at: None,
                window,
            }
            .left()
        };
        assert_eq!(left(Some(300)), "46% of 5-hour limit left");
        assert_eq!(left(Some(1_440)), "46% of daily limit left");
        assert_eq!(left(Some(10_080)), "46% of weekly limit left");
        assert_eq!(left(Some(43_200)), "46% of monthly limit left");
        // A length it can't name is left out, never guessed.
        assert_eq!(left(Some(77)), "46% left");
        assert_eq!(left(None), "46% left");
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
        let limits = json!({"result": {"rateLimits": {"primary": {"usedPercent": 34.4, "resetsAt": 100, "windowDurationMins": 300}}}});
        let a = catalog(&who, &models, &limits).unwrap();
        assert_eq!(a.label, "ChatGPT Plus");
        let ids: Vec<_> = a.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gpt-6-luna", "gpt-6.3-astra"]);
        assert_eq!(cheapest(&a.models).unwrap().id, "gpt-6-luna");
        assert_eq!(
            a.usage,
            Some(Usage {
                used: 34,
                resets_at: Some(100),
                window: Some(300)
            })
        );
        let out = json!({"result": {"account": null}});
        assert_eq!(
            catalog(&out, &models, &limits),
            Err(Why::SignedOut.say("Sign in to Codex"))
        );
        let weekly = json!({"result": {"rateLimits": {
            "primary": {"usedPercent": 20, "resetsAt": 100},
            "secondary": {"usedPercent": 100, "resetsAt": 900, "windowDurationMins": 10080}
        }}});
        let a = catalog(&who, &models, &weekly).unwrap();
        assert_eq!(
            a.usage,
            Some(Usage {
                used: 100,
                resets_at: Some(900),
                window: Some(10_080)
            })
        );
    }
    /// Homebrew installs in a different folder on Intel Macs.
    #[cfg(target_os = "macos")]
    #[test]
    fn codex_is_found_in_homebrew_on_any_mac() {
        for place in ["/opt/homebrew/bin/codex", "/usr/local/bin/codex"] {
            assert!(APP.places.contains(&place), "{place}");
        }
    }
    /// Every way OpenAI says there's no room hands the action to the next AI.
    #[test]
    fn a_busy_codex_lets_the_next_ai_try() {
        for said in [
            "exceeded retry limit, last status: 429 Too Many Requests",
            "Selected model is at capacity. Please try a different model.",
            "We're currently experiencing high demand.",
            "Our servers are currently overloaded.",
        ] {
            let words = failure(&json!({"message": said}));
            assert!(words.why == Why::Busy, "{said}");
        }
    }
}
