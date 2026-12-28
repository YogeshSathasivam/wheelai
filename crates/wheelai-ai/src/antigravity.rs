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
use std::{path::PathBuf, sync::Arc};

/// Antigravity on the shared engine.
pub(crate) static RECIPE: acp::Recipe = acp::Recipe {
    slot: 1,
    launch,
    failure,
    unfinished: Why::Unfinished.say("Antigravity could not finish. Try again."),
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
    let home = scratch()?;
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

/// Antigravity's app. The Developer ID team and identifier were read from Google's builds for
/// Apple silicon and Intel Macs.
const APP: app::App = app::App {
    places: if cfg!(windows) {
        &[r"%LOCALAPPDATA%\agy\bin\agy.exe"]
    } else {
        &["~/.local/bin/agy"]
    },
    maker: app::Maker {
        team: "EQHXZ8M8AV",
        identifier: Some("cli"),
        publisher: "Google LLC",
    },
    missing: Why::Missing.say("Install the Antigravity CLI"),
    unsigned: Why::Unsigned.say("Antigravity signature verification failed"),
};
/// The release line this build was tested against.
const TESTED: (&str, Fault) = (
    "1.",
    Why::Untested.say("Antigravity version outside the tested range"),
);
static EXECUTABLE: app::Checked<PathBuf> = app::Checked::new();

/// The Antigravity on this computer, checked.
fn executable(cancel: &AtomicBool) -> Check<Arc<PathBuf>> {
    EXECUTABLE.get(APP.find()?, |path| {
        APP.tested(path, TESTED, |dir| {
            Session::new(path, 15, cancel)?.invoke(dir, &["--version"], "")
        })
    })
}

pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let (_, reply) = acp::catalog(&RECIPE, cancel)?;
    catalog(&reply)
}
/// The plan and models in a `session/new` reply. Google doesn't say how much of the
/// allowance each model uses, so their API prices order them, Antigravity's own default first
/// among equals.
fn catalog(reply: &Value) -> Check<Account> {
    let options = reply["result"]["configOptions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"] == "model")
        .ok_or(Why::SignedOut.say("Sign in to Antigravity"))?;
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
            cost: level(price(id)),
            efforts: vec![],
            fast: false,
        })
    }
    if models.is_empty() {
        return Err(Why::Broken.say("No Antigravity models available"));
    }
    models.sort_by(|a, b| {
        let by_price = price(&a.id).total_cmp(&price(&b.id));
        by_price.then((a.id != current).cmp(&(b.id != current)))
    });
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
    let path = APP.find()?.path;
    APP.genuine(&path)?;
    app::sign_in(
        Session::new(&path, 300, cancel)?,
        &["login"],
        Why::Broken.say("Antigravity sign-in did not finish"),
    )
}

/// Antigravity's own failure, from its lowercased message, in words for the user.
fn failure(message: &str) -> Fault {
    if ["quota", "exhausted", "rate limit", "limit reached", "429"]
        .iter()
        .any(|w| message.contains(w))
    {
        Why::Limit.say("Antigravity limit reached. Try again later.")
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
        Why::SignedOut.say("Sign in to Antigravity to continue")
    } else if message.contains("network") || message.contains("connect") {
        Why::Unreachable.say("Antigravity is unreachable. Check your connection.")
    } else {
        Why::Unfinished.say("Antigravity could not finish. Try again.")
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
                    {"name": "Gemini Carbon", "value": "gemini-4-carbon"},
                    {"name": "Gemini Hydrogen", "value": "gemini-4-hydrogen"},
                    {"name": "Gemini Helium", "value": "gemini-helium"},
                    {"name": "Bad", "value": "x --flag"}
                ]}
            ]
        }});
        let a = catalog(&reply).unwrap();
        assert_eq!(a.label, "Google AI Pro · Trial");
        assert_eq!(a.models.len(), 3);
        assert_eq!(cheapest(&a.models).unwrap().id, "gemini-helium");
        let signed_out = json!({"result": {"configOptions": []}});
        assert_eq!(
            catalog(&signed_out),
            Err(Why::SignedOut.say("Sign in to Antigravity"))
        );
    }
    #[test]
    fn failures_hand_over_when_unanswered() {
        assert!(failure("resource exhausted: quota").why.handover());
        assert!(failure("authentication required").why.handover());
        assert!(failure("network error").why.handover());
        assert!(!failure("something odd").why.handover());
    }
}
