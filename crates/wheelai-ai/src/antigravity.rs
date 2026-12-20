//! Google Antigravity CLI (`agy`): a Google-signed executable run through the shared Agent
//! Client Protocol engine (`acp`), with every tool denied, no telemetry, no paid credits and none
//! of Google's optional add-ons.
//!
//! Antigravity has no switch that removes its tools, so each run gets a throwaway settings folder
//! whose rules deny every file read and write, command, web page and MCP tool, and which asks
//! before any other tool. The engine also ends an action on any tool call. The user's own
//! Antigravity settings, hooks, MCP servers, plug-ins and history stay out; the CLI reads its own
//! sign-in from the system credential store. Antigravity keeps a record of each conversation, so
//! a process runs one action and is then replaced, its folder deleted.
use super::*;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// The release line this build was tested against.
const TESTED: &str = "1.";
/// Antigravity on the shared engine.
pub(crate) static RECIPE: acp::Recipe = acp::Recipe {
    slot: 1,
    launch,
    failure,
    unfinished: "Antigravity could not finish. Try again.",
    // Rewriting needs little thought, and less is faster.
    effort: |_| Some(("thought_level", "low")),
    // The whole folder goes when the process does, after its one action.
    forget: |_, _| {},
    uses: 1,
};
/// The settings every run takes. Deny rules win over every other rule and mode.
fn settings() -> Value {
    json!({
        "toolPermission": "strict",
        "allowNonWorkspaceAccess": false,
        "useG1Credits": false,
        "permissions": {"deny": [
            "read_file(*)",
            "write_file(*)",
            "command(*)",
            "read_url(*)",
            "execute_url(*)",
            "download_url(*)",
            "mcp(*)",
        ]},
    })
}
fn launch(cancel: &AtomicBool) -> Check<acp::Launch> {
    let path = executable(cancel)?;
    let home = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let data = home.path().join("antigravity");
    std::fs::create_dir_all(data.join("antigravity-cli"))
        .and_then(|_| {
            std::fs::write(
                data.join("antigravity-cli").join("settings.json"),
                settings().to_string(),
            )
        })
        .map_err(|_| "Cannot prepare request")?;
    let args = [
        "acp",
        "--disable-telemetry",
        "--include-default-customizations=false",
        "--gemini-dir",
    ];
    let mut args: Vec<String> = args.into_iter().map(String::from).collect();
    args.push(data.to_string_lossy().into_owned());
    Ok(acp::Launch {
        path,
        args,
        env: vec![],
        home,
        login: String::new(),
    })
}

fn binary() -> Check<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or("Home unavailable")?;
        let path = PathBuf::from(home)
            .join(".local/bin/agy")
            .canonicalize()
            .map_err(|_| "Install the Antigravity CLI")?;
        if signed(&path, TEAM, IDENTIFIER) {
            return Ok(path);
        }
        Err("Antigravity signature verification failed")
    }
    #[cfg(windows)]
    {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Home unavailable")?);
        let path = local
            .join(r"agy\bin\agy.exe")
            .canonicalize()
            .map_err(|_| "Install the Antigravity CLI")?;
        if crate::win::signed(&path, "Google LLC")? {
            return Ok(path);
        }
        Err("Antigravity signature verification failed")
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Err("Provider blocked pending native signature verification")
}
/// Google's Apple Developer ID and the CLI's code-signing identifier, read from Google's own
/// builds for Apple silicon and Intel Macs.
#[cfg(target_os = "macos")]
const TEAM: &str = "EQHXZ8M8AV";
#[cfg(target_os = "macos")]
const IDENTIFIER: &str = "cli";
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
    let (_, version) = Session::new(&path, 15, cancel)?.invoke(dir.path(), &["--version"], "")?;
    if !version.starts_with(TESTED.as_bytes()) {
        return Err("Antigravity version outside the tested range");
    }
    let p = Arc::new(path);
    *EXECUTABLE.lock().map_err(|_| "Provider unavailable")? = Some(p.clone());
    Ok(p)
}

pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let (_, reply) = acp::catalog(&RECIPE, cancel)?;
    catalog(&reply)
}
/// The plan and models in a `session/new` reply. Antigravity's default model comes first and is
/// treated as the cheapest, as it uses the least of the plan's allowance.
fn catalog(reply: &Value) -> Check<Account> {
    let options = reply["result"]["configOptions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"] == "model")
        .ok_or("Sign in to Antigravity")?;
    let current = options["currentValue"].as_str().unwrap_or_default();
    let mut models: Vec<Model> = vec![];
    for o in options["options"].as_array().into_iter().flatten() {
        let Some(id) = o["value"].as_str().filter(|id| model_id(id)) else {
            continue;
        };
        if models.iter().any(|m| m.id == id) {
            continue;
        }
        models.push(Model {
            id: id.into(),
            name: o["name"].as_str().unwrap_or(id).to_string(),
            detail: String::new(),
            cost: u8::from(id != current),
            efforts: vec![],
        })
    }
    if models.is_empty() {
        return Err("No Antigravity models available");
    }
    models.sort_by_key(|m| m.cost);
    let plan = reply["result"]["_meta"]["antigravity"]["tier"]["name"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 64
                && s.chars()
                    .all(|c| c.is_alphanumeric() || " ·-()".contains(c))
        })
        .unwrap_or("Google account");
    Ok(Account {
        label: plan.into(),
        models,
        usage: None,
    })
}

pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let path = binary()?;
    let dir = tempfile::tempdir().map_err(|_| "Temporary directory unavailable")?;
    let (ok, _) =
        Session::new(&path, 300, cancel)?
            .signing_in()
            .invoke(dir.path(), &["login"], "")?;
    ok.then_some(()).ok_or("Antigravity sign-in did not finish")
}

/// Antigravity's own failure, from its lowercased message, in words for the user.
fn failure(message: &str) -> &'static str {
    if ["quota", "exhausted", "rate limit", "limit reached", "429"]
        .iter()
        .any(|w| message.contains(w))
    {
        "Antigravity limit reached. Try again later."
    } else if [
        "auth",
        "sign in",
        "log in",
        "login",
        "credential",
        "401",
        "403",
    ]
    .iter()
    .any(|w| message.contains(w))
    {
        "Sign in to Antigravity to continue"
    } else if message.contains("network") || message.contains("connect") {
        "Antigravity is unreachable. Check your connection."
    } else {
        "Antigravity could not finish. Try again."
    }
}
pub fn rewrite(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    acp::ask(&RECIPE, model, prompt, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tool_is_denied() {
        let s = settings();
        let deny: Vec<&str> = s["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for action in [
            "read_file",
            "write_file",
            "command",
            "read_url",
            "execute_url",
            "download_url",
            "mcp",
        ] {
            assert!(deny.contains(&format!("{action}(*)").as_str()), "{action}");
        }
        assert_eq!(s["useG1Credits"], false);
        assert_eq!(s["toolPermission"], "strict");
    }
    #[test]
    fn model_catalog() {
        let reply = json!({"result": {
            "_meta": {"antigravity": {"tier": {"name": "Google AI Pro · Trial"}}},
            "configOptions": [
                {"id": "mode", "options": []},
                {"id": "model", "currentValue": "gemini-helium", "options": [
                    {"name": "Gemini Hydrogen", "value": "gemini-4-hydrogen"},
                    {"name": "Gemini Helium", "value": "gemini-helium"},
                    {"name": "Bad", "value": "x --flag"}
                ]}
            ]
        }});
        let a = catalog(&reply).unwrap();
        assert_eq!(a.label, "Google AI Pro · Trial");
        assert_eq!(a.models.len(), 2);
        assert_eq!(cheapest(&a.models).unwrap().id, "gemini-helium");
        let signed_out = json!({"result": {"configOptions": []}});
        assert_eq!(catalog(&signed_out), Err("Sign in to Antigravity"));
    }
    #[test]
    fn failures_hand_over_when_unanswered() {
        assert!(handover(failure("resource exhausted: quota")));
        assert!(handover(failure("authentication required")));
        assert!(handover(failure("network error")));
        assert!(!handover(failure("something odd")));
    }
}
