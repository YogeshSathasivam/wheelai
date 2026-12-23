//! GitHub Copilot CLI: a GitHub-signed executable run with no tools, no MCP servers, no custom
//! instructions, no telemetry, no session sync and no auto-update.
//!
//! Every run gets a throwaway Copilot home holding only which GitHub user is signed in (never a
//! token: the CLI reads its own from the system credential store), so the user's Copilot config,
//! plugins and history stay out. Actions run through the shared Agent Client Protocol engine
//! (`acp`), which keeps `copilot --acp` warm and also lists the models.
use super::*;
use serde_json::json;
use std::{path::PathBuf, sync::Arc};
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
/// Copilot on the shared engine.
pub(crate) static RECIPE: acp::Recipe = acp::Recipe {
    slot: 0,
    launch,
    failure,
    unfinished: Why::Unfinished.say("Copilot could not finish. Try again."),
    // GPT models take a low effort; other families keep their default.
    effort: |id| {
        id.starts_with("gpt-")
            .then_some(("reasoning_effort", "low"))
    },
    forget: |home, sid| {
        let _ = std::fs::remove_dir_all(home.join("session-state").join(sid));
    },
    uses: 25,
};
fn launch(cancel: &AtomicBool) -> Check<acp::Launch> {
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
    Ok(acp::Launch {
        path,
        args: args.into_iter().map(String::from).collect(),
        env: vec![
            ("COPILOT_HOME", home.path().into()),
            ("COPILOT_AUTO_UPDATE", "false".into()),
        ],
        home,
        login,
    })
}

/// The Copilot on this computer, not checked yet.
fn installed() -> Check<app::Build> {
    #[cfg(target_os = "macos")]
    let places = {
        let home = std::env::var_os("HOME").ok_or("Home unavailable")?;
        [
            PathBuf::from(home).join(".local/bin/copilot"),
            "/opt/homebrew/bin/copilot".into(),
            "/usr/local/bin/copilot".into(),
        ]
    };
    #[cfg(windows)]
    let places = {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Home unavailable")?);
        // WinGet's per-user and per-machine installs, then its link.
        let mut places = vec![local.join(r"GitHubCopilotCLI\copilot.exe")];
        if let Some(programs) = std::env::var_os("ProgramFiles") {
            places.push(PathBuf::from(programs).join(r"GitHubCopilotCLI\copilot.exe"))
        }
        places.push(local.join(r"Microsoft\WinGet\Links\copilot.exe"));
        places
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let places: [PathBuf; 0] = [];
    app::find(places).ok_or(Why::Missing.say("Install the GitHub Copilot CLI"))
}
/// Checks that a build is GitHub's own.
fn genuine(path: &Path) -> Check<()> {
    made_by(path, ("VEKTX9H2N7", "copilot"), "GitHub, Inc.")?
        .then_some(())
        .ok_or(Why::Unsigned.say("Copilot signature verification failed"))
}
static EXECUTABLE: app::Checked<PathBuf> = app::Checked::new();

fn executable(cancel: &AtomicBool) -> Check<Arc<PathBuf>> {
    EXECUTABLE.get(installed()?, |path| check(path, cancel))
}
/// Checks a build's signature and version.
fn check(path: &Path, cancel: &AtomicBool) -> Check<PathBuf> {
    genuine(path)?;
    let dir = scratch()?;
    let (_, version) = session(path, 15, cancel, dir.path())?.invoke(
        dir.path(),
        &["--version", "--no-auto-update"],
        "",
    )?;
    if !version.starts_with(TESTED.as_bytes()) {
        return Err(Why::Untested.say("Copilot version outside the tested range"));
    }
    Ok(path.into())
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
    let config: Value =
        serde_json::from_str(&text).map_err(|_| Why::SignedOut.say("Sign in to Copilot"))?;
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
    let last =
        user(&config["lastLoggedInUser"], false).ok_or(Why::SignedOut.say("Sign in to Copilot"))?;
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
pub(crate) fn home() -> Check<(TempDir, String)> {
    let path = PathBuf::from(user_home().ok_or("Home unavailable")?)
        .join(".copilot")
        .join("config.json");
    let mut raw = String::new();
    std::fs::File::open(path)
        .map_err(|_| Why::SignedOut.say("Sign in to Copilot"))?
        .take(1 << 20)
        .read_to_string(&mut raw)
        .map_err(|_| Why::SignedOut.say("Sign in to Copilot"))?;
    let (config, login) = identity(&raw)?;
    let dir = scratch()?;
    std::fs::write(dir.path().join("config.json"), config).map_err(|_| "Cannot prepare request")?;
    Ok((dir, login))
}

pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let (login, reply) = acp::catalog(&RECIPE, cancel)?;
    catalog(&reply, login)
}
/// The models in a `session/new` reply. Copilot offers none until someone is signed in.
/// Copilot Free may offer only Auto, where Copilot picks the model, so Auto stays; it is ranked
/// as medium cost unless Copilot prices it, so a cheap named model wins when there is one.
fn catalog(reply: &Value, login: String) -> Check<Account> {
    let options = reply["result"]["configOptions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["id"] == "model")
        .ok_or(Why::SignedOut.say("Sign in to Copilot"))?;
    let mut models: Vec<Model> = vec![];
    for o in options["options"].as_array().into_iter().flatten() {
        let Some(id) = o["value"].as_str().filter(|id| model_id(id)) else {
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
            _ if id == "auto" => 1,
            _ => cost(id),
        };
        let (name, detail) = if id == "auto" {
            (
                "Auto".into(),
                "Copilot picks the model for each action".into(),
            )
        } else {
            (
                o["name"].as_str().unwrap_or(id).to_string(),
                o["description"].as_str().unwrap_or_default().to_string(),
            )
        };
        models.push(Model {
            id: id.into(),
            name,
            detail,
            cost: if multiplier > 1. { 3 } else { price },
            efforts: vec![],
            fast: false,
        })
    }
    if models.is_empty() {
        return Err(Why::Broken.say("No Copilot models available"));
    }
    Ok(Account {
        label: login,
        models,
        usage: None,
    })
}

pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let path = installed()?.path;
    genuine(&path)?;
    let dir = scratch()?;
    let (ok, _) = Session::new(&path, 300, cancel)?
        .signing_in()
        .env("COPILOT_AUTO_UPDATE", "false")
        .invoke(dir.path(), &["login", "--web-flow"], "")?;
    ok.then_some(())
        .ok_or(Why::Broken.say("Copilot sign-in did not finish"))
}

/// Copilot's own failure, from its lowercased message, in words for the user.
fn failure(message: &str) -> Fault {
    if ["rate limit", "quota", "premium", "limit reached"]
        .iter()
        .any(|w| message.contains(w))
    {
        Why::Limit.say("Copilot limit reached. Try again later.")
    } else if ["auth", "log in", "login", "401", "403"]
        .iter()
        .any(|w| message.contains(w))
    {
        Why::SignedOut.say("Sign in to Copilot to continue")
    } else if message.contains("network") || message.contains("connect") {
        Why::Unreachable.say("Copilot is unreachable. Check your connection.")
    } else {
        Why::Unfinished.say("Copilot could not finish. Try again.")
    }
}
pub fn rewrite(model: &Model, prompt: &str, cancel: &AtomicBool) -> Check<String> {
    acp::ask(&RECIPE, model, prompt, cancel)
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
        assert_eq!(a.models.len(), 4);
        assert_eq!((a.models[0].id.as_str(), a.models[0].cost), ("auto", 1));
        assert_eq!(a.models[1].cost, 3);
        assert_eq!(cheapest(&a.models).unwrap().id, "gpt-6-luna");
        // Copilot Free can offer only Auto; it must still be usable.
        let free = json!({"result": {"configOptions": [
            {"id": "model", "options": [{"value": "auto", "name": "Auto"}]}
        ]}});
        let a = catalog(&free, "octo".into()).unwrap();
        assert_eq!(cheapest(&a.models).unwrap().id, "auto");
        let signed_out = json!({"result": {"configOptions": [{"id": "mode", "options": []}]}});
        assert_eq!(
            catalog(&signed_out, String::new()),
            Err(Why::SignedOut.say("Sign in to Copilot"))
        );
    }
}
