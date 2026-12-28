//! AIs reached over their official HTTPS APIs with the user's own key: OpenRouter, Groq, Gemini,
//! OpenAI, Mistral and DeepSeek through the OpenAI-style chat API, xAI through its Responses API
//! and Anthropic through its Messages API. The Anthropic sign-in sends the same Anthropic request
//! with the `ant` app's token in place of a key (see `ant`). Azure OpenAI, Cloudflare Workers AI
//! and any other OpenAI-compatible service use the chat API at the address the user gave (see
//! `place`).
//!
//! Each request carries only the rules, the instruction and the selected text. No tools, files
//! or history. The answer is checked by [`crate::rewrite`] like any other. Provider errors become
//! short, fixed messages; nothing the provider says reaches the screen or a log.
mod catalog;
pub(crate) mod free;

use crate::place::{self, Place};
use crate::prices::{level, price};
use crate::{Account, CANCELLED, Check, Fault, Kind, Model, Usage, Why, ant, keys, net, reply};
use catalog::{models, strict};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

/// What the user reads when this AI can't run an action. Fixed per AI, so no provider text is
/// ever shown.
struct Words {
    missing: Fault,
    refused: Fault,
    limit: Fault,
    credit: Fault,
    offline: Fault,
    busy: Fault,
    failed: Fault,
}
macro_rules! words {
    ($name:literal, $missing:expr, $refused:expr) => {
        Words {
            missing: $missing,
            refused: $refused,
            limit: Why::Limit.say(concat!($name, " limit reached. Try again later.")),
            credit: Why::NoCredit.say(concat!($name, " is out of credit")),
            offline: Why::Unreachable
                .say(concat!($name, " is unreachable. Check your connection.")),
            busy: Why::Busy.say(concat!($name, " is busy. Try again soon.")),
            failed: Why::Unfinished.say(concat!($name, " could not finish. Try again.")),
        }
    };
    ($name:literal) => {
        words!(
            $name,
            Why::NoKey.say(concat!("Add your ", $name, " key")),
            Why::KeyRefused.say(concat!("Your ", $name, " key was refused"))
        )
    };
}
fn words(kind: Kind) -> Words {
    match kind {
        Kind::OpenRouter => words!(
            "OpenRouter",
            Why::SignedOut.say("Sign in to OpenRouter"),
            Why::SignedOut.say("Sign in to OpenRouter again")
        ),
        Kind::Groq => words!("Groq"),
        Kind::Gemini => words!("Gemini"),
        Kind::Anthropic => words!("Anthropic"),
        Kind::AnthropicSignIn => words!(
            "Anthropic",
            ant::SIGNED_OUT,
            Why::SignedOut.say("Sign in to Anthropic again")
        ),
        Kind::Mistral => words!("Mistral"),
        Kind::DeepSeek => words!("DeepSeek"),
        Kind::Xai => words!("xAI"),
        Kind::Azure => words!(
            "Azure OpenAI",
            Why::NoKey.say("Add your Azure OpenAI details"),
            Why::KeyRefused.say("Your Azure OpenAI key was refused")
        ),
        Kind::Cloudflare => words!(
            "Cloudflare",
            Why::NoKey.say("Add your Cloudflare details"),
            Why::KeyRefused.say("Your Cloudflare key was refused")
        ),
        Kind::Compatible => words!(
            "Your service",
            Why::NoKey.say("Add your service's details"),
            Why::KeyRefused.say("Your service's key was refused")
        ),
        _ => words!("OpenAI"),
    }
}
/// The API an AI speaks: the Anthropic sign-in speaks Anthropic's.
fn wire(kind: Kind) -> Kind {
    match kind {
        Kind::AnthropicSignIn => Kind::Anthropic,
        kind => kind,
    }
}
/// The fixed address of an AI that has one.
fn base(kind: Kind) -> &'static str {
    match wire(kind) {
        Kind::OpenRouter => "https://openrouter.ai/api/v1",
        Kind::Groq => "https://api.groq.com/openai/v1",
        Kind::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
        Kind::Anthropic => "https://api.anthropic.com/v1",
        Kind::Mistral => "https://api.mistral.ai/v1",
        Kind::DeepSeek => "https://api.deepseek.com",
        Kind::Xai => "https://api.grok.com/v1",
        _ => "https://api.openai.com/v1",
    }
}
/// How a request shows who is asking: a pasted key, or the `ant` sign-in's token.
#[derive(Clone)]
enum Auth {
    Key(String),
    Token(String),
}
const ANTHROPIC_VERSION: &str = "2026-10-21";
/// The headers that identify the user to the provider, and WheelAI to OpenRouter.
fn headers(kind: Kind, auth: &Auth) -> Vec<(&'static str, String)> {
    let key = match auth {
        // A sign-in's token goes as a bearer token, never as a key. `/v1/models` may need the
        // OAuth beta header, and `/v1/messages` accepts it.
        Auth::Token(token) => {
            return vec![
                ("Authorization", format!("Bearer {token}")),
                ("anthropic-version", ANTHROPIC_VERSION.into()),
                ("anthropic-beta", "oauth-2025-04-20".into()),
            ];
        }
        Auth::Key(key) => key,
    };
    match kind {
        Kind::Anthropic => vec![
            ("x-api-key", key.to_string()),
            ("anthropic-version", ANTHROPIC_VERSION.into()),
        ],
        Kind::OpenRouter => vec![
            ("Authorization", format!("Bearer {key}")),
            (
                "HTTP-Referer",
                "https://github.com/YogeshSathasivam/wheelai".into(),
            ),
            ("X-OpenRouter-Title", "WheelAI".into()),
        ],
        Kind::Azure => vec![("api-key", key.to_string())],
        _ => vec![("Authorization", format!("Bearer {key}"))],
    }
}
/// One AI's address and key, and the model the user named when the service names them per user.
#[derive(Clone)]
struct Client {
    kind: Kind,
    base: String,
    auth: Auth,
    model: Option<String>,
}
impl Client {
    fn new(kind: Kind, key: &str, place: Option<Place>) -> Self {
        let (base, model) = match place {
            Some(p) => (p.base, p.model),
            None => (base(kind).to_string(), None),
        };
        Self {
            kind,
            base,
            auth: Auth::Key(key.to_string()),
            model,
        }
    }
    /// The AI's saved key, and its saved address when it has no fixed one. The Anthropic sign-in
    /// has the `ant` app's token instead, and no key at all.
    fn saved(kind: Kind, cancel: &AtomicBool) -> Check<Self> {
        if kind == Kind::AnthropicSignIn {
            return Ok(Self {
                kind,
                base: base(kind).into(),
                auth: Auth::Token(ant::token(cancel)?),
                model: None,
            });
        }
        let missing = words(kind).missing;
        let key = keys::load(kind.id()).ok_or(missing)?;
        let place = match kind.ask() {
            Some(_) => Some(place::load(kind).ok_or(missing)?),
            None => None,
        };
        Ok(Self::new(kind, &key, place))
    }
}
/// Calls the API and returns the JSON of a successful reply, or the AI's fixed message. An
/// address the user gave that isn't there asks for the details again. A refused sign-in token is
/// renewed and tried once more, only if `ant` has a different one.
fn call(
    c: &Client,
    path: &str,
    body: Option<&Value>,
    limits: (u64, usize),
    cancel: &AtomicBool,
) -> Check<Value> {
    let r = send(c, path, body, limits, cancel)?;
    if r.status == 401
        && let Auth::Token(refused) = &c.auth
        && let Some(token) = ant::renew(refused, cancel)?
    {
        let c = Client {
            auth: Auth::Token(token),
            ..c.clone()
        };
        return judge(&c, send(&c, path, body, limits, cancel)?);
    }
    judge(c, r)
}
/// Sends one request.
fn send(
    c: &Client,
    path: &str,
    body: Option<&Value>,
    (seconds, limit): (u64, usize),
    cancel: &AtomicBool,
) -> Check<net::Response> {
    let h = headers(c.kind, &c.auth);
    let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let url = format!("{}{path}", c.base);
    match net::request(&url, &h, body, seconds, limit, cancel) {
        Err(e) if e == net::OFFLINE => Err(words(c.kind).offline),
        r => r,
    }
}
/// The JSON of a successful reply, or the AI's fixed message.
fn judge(c: &Client, r: net::Response) -> Check<Value> {
    let w = words(c.kind);
    match r.status {
        200..=299 => serde_json::from_slice(&r.body).map_err(|_| w.failed),
        401 | 403 => Err(refusal(&r.body, &w)),
        402 => Err(w.credit),
        404 if c.kind.ask().is_some() => Err(w.missing),
        429 => Err(rate(&r.body, &w)),
        500..=599 => Err(w.busy),
        _ => Err(w.failed),
    }
}
/// A refusal is a bad key, or a good one on an account with no credit left, as xAI says.
fn refusal(body: &[u8], w: &Words) -> Fault {
    let text = String::from_utf8_lossy(body).to_ascii_lowercase();
    if ["credits", "balance", "billing"]
        .iter()
        .any(|x| text.contains(x))
    {
        w.credit
    } else {
        w.refused
    }
}
/// A 429 is a daily quota or used-up credit, which lasts, or a per-minute limit, which passes.
/// The reply is only searched for these words; it's never shown or logged.
fn rate(body: &[u8], w: &Words) -> Fault {
    let text = String::from_utf8_lossy(body).to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|x| text.contains(x));
    if has(&["per-day", "per day", "per_day", "perday", "daily"]) {
        w.limit
    } else if has(&["insufficient_quota"]) {
        w.credit
    } else {
        w.busy
    }
}
const LIST: (u64, usize) = (20, 8 << 20);
const RUN: (u64, usize) = (60, 256 << 10);

/// The key's plan and models. OpenRouter also says how many free uses are left today. A service
/// the user named a model for may have no list; that model is then checked on first use.
fn read(c: &Client, cancel: &AtomicBool) -> Check<Account> {
    let kind = c.kind;
    let w = words(kind);
    let mut label = match &c.auth {
        Auth::Key(key) => format!("Key ending {}", keys::tail(key)),
        Auth::Token(_) => "Signed in with ant".into(),
    };
    let mut usage = None;
    if kind == Kind::OpenRouter {
        free::allowed()?;
        let info = call(c, "/key", None, LIST, cancel)?;
        let d = &info["data"];
        label = "Signed in".into();
        if d["is_free_tier"] == true {
            let daily = &d["free_model_daily_requests"];
            if let (Some(used), Some(limit)) = (daily["used"].as_u64(), daily["limit"].as_u64()) {
                let left = limit.saturating_sub(used);
                label = format!("{left} free uses left today");
                usage = (used.min(limit) * 100)
                    .checked_div(limit)
                    .map(|used| Usage {
                        used: used as u8,
                        resets_at: None,
                        window: Some(free::DAY / 60),
                    });
            } else {
                label = "Free account".into();
            }
        }
    }
    let list = match kind {
        Kind::Cloudflare => {
            let search = Client {
                base: c.base.trim_end_matches("/v1").into(),
                ..c.clone()
            };
            let path = "/models/search?task=Text%20Generation&per_page=100";
            call(&search, path, None, LIST, cancel)
        }
        _ => call(c, "/models", None, LIST, cancel),
    };
    let list = match list {
        Err(e)
            if c.model.is_some()
                && kind == Kind::Compatible
                && (e == w.failed || e == w.missing) =>
        {
            Value::Null
        }
        list => list?,
    };
    let models = match &c.model {
        Some(id) => vec![Model {
            id: id.clone(),
            name: id.clone(),
            detail: String::new(),
            cost: level(price(id)),
            efforts: vec![],
        }],
        None => models(wire(kind), &list),
    };
    if kind == Kind::OpenRouter {
        free::remember(models.iter().map(|m| m.id.clone()).collect());
        if models.is_empty() {
            return Err(free::NONE_FREE);
        }
        // The free uses come back at midnight UTC.
        if let Some(u) = usage.as_mut() {
            let now = crate::now();
            u.resets_at = Some(now - now % free::DAY + free::DAY)
        }
    }
    if models.is_empty() {
        return Err(w.failed);
    }
    Ok(Account {
        label,
        models,
        usage,
    })
}
pub fn account(kind: Kind, cancel: &AtomicBool) -> Check<Account> {
    read(&Client::saved(kind, cancel)?, cancel)
}
/// Checks a pasted key, and the address for an AI that needs one, by reading its models. Saves
/// them only if the provider accepts them.
pub fn add_key(
    kind: Kind,
    key: &str,
    address: &str,
    model: &str,
    cancel: &AtomicBool,
) -> Check<Account> {
    let key = key.trim();
    if !keys::valid(key) {
        return Err("That doesn't look like a key".into());
    }
    let place = match kind.ask() {
        Some(_) => Some(place::parse(kind, address, model)?),
        None => None,
    };
    let named = place.as_ref().is_some_and(|p| p.model.is_some());
    let w = words(kind);
    let account = read(&Client::new(kind, key, place), cancel).map_err(|e| match kind {
        Kind::Cloudflare if e == w.missing => "Check the account ID".into(),
        Kind::Compatible if e == w.failed && !named => "Check the address, or enter a model".into(),
        _ if e == w.missing => "Check the address".into(),
        _ => e,
    })?;
    // Given up while the provider answered: nothing is kept.
    if cancel.load(Ordering::Acquire) {
        return Err(CANCELLED);
    }
    let save = || keys::save(kind.id(), key);
    if kind.ask().is_some() {
        replace(
            || place::forget(kind),
            save,
            || place::save(kind, address, model),
        )?
    } else {
        save()?
    }
    Ok(account)
}
/// Replaces a key and its address. The old address goes first and the new one comes last, so a
/// step that fails leaves the AI asking for its details, never an old key next to a new address.
fn replace(
    forget_address: impl FnOnce() -> Check<()>,
    save_key: impl FnOnce() -> Check<()>,
    save_address: impl FnOnce() -> Check<()>,
) -> Check<()> {
    forget_address()?;
    save_key()?;
    save_address()
}
/// The JSON Schema every answer must match.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": false
    })
}
/// The request body for this AI.
fn body(kind: Kind, model: &str, rules: &str, task: &str) -> Value {
    let kind = wire(kind);
    if kind == Kind::Anthropic {
        return json!({
            "model": model,
            "max_tokens": 8192,
            "system": rules,
            "messages": [{"role": "user", "content": task}],
            "output_config": {"format": {"type": "json_schema", "schema": schema()}}
        });
    }
    // xAI's Responses API, which keeps a copy for 30 days unless told not to. No tools are
    // sent, so Grok can't search the web or X.
    if kind == Kind::Xai {
        return json!({
            "model": model,
            "instructions": rules,
            "input": task,
            "store": false,
            "text": {"format": {"type": "json_schema", "name": "rewrite", "strict": true, "schema": schema()}}
        });
    }
    let format = if strict(kind, model) {
        json!({"type": "json_schema", "json_schema": {"name": "rewrite", "strict": true, "schema": schema()}})
    } else {
        json!({"type": "json_object"})
    };
    let mut b = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": rules},
            {"role": "user", "content": task}
        ],
        "response_format": format
    });
    match kind {
        // Don't keep a copy for the dashboard.
        Kind::OpenAi => b["store"] = json!(false),
        // Thinking is on by default and only slows a rewrite down.
        Kind::DeepSeek => b["thinking"] = json!({"type": "disabled"}),
        _ => {}
    }
    b
}
/// The answer's text, from whichever API replied. Workers AI can hand back the JSON answer
/// already parsed.
fn answer(kind: Kind, r: &Value) -> Option<String> {
    fn text<'a>(items: &'a Value, of: &str) -> Option<&'a str> {
        items.as_array()?.iter().find(|c| c["type"] == of)?["text"].as_str()
    }
    let text = match wire(kind) {
        Kind::Anthropic if r["stop_reason"] == "refusal" => None,
        Kind::Anthropic => text(&r["content"], "text"),
        Kind::Xai => {
            let message = r["output"]
                .as_array()?
                .iter()
                .find(|o| o["type"] == "message")?;
            text(&message["content"], "output_text")
        }
        _ => match &r["choices"][0]["message"]["content"] {
            content @ Value::Object(_) => return Some(content.to_string()),
            content => content.as_str(),
        },
    };
    text.map(str::to_string)
}
/// Where this AI takes a rewrite.
fn path(kind: Kind) -> &'static str {
    match wire(kind) {
        Kind::Anthropic => "/messages",
        Kind::Xai => "/responses",
        _ => "/chat/completions",
    }
}
/// The model id this AI expects. The model the user named for their service wins over the one
/// saved in the AI list, and Workers AI ids start with `@`.
fn model_for(c: &Client, model: &str) -> String {
    match (&c.model, c.kind) {
        (Some(named), _) => named.clone(),
        (None, Kind::Cloudflare) => format!("@{model}"),
        _ => model.to_string(),
    }
}
/// Rewrites with the user's key and returns the checked `text` of the answer. DeepSeek can
/// answer with nothing at all; it gets one more try.
pub fn rewrite(
    kind: Kind,
    model: &str,
    rules: &str,
    instruction: &str,
    text: &str,
    cancel: &AtomicBool,
) -> Check<String> {
    rewrite_with(
        &Client::saved(kind, cancel)?,
        model,
        rules,
        instruction,
        text,
        cancel,
    )
}
fn rewrite_with(
    c: &Client,
    model: &str,
    rules: &str,
    instruction: &str,
    text: &str,
    cancel: &AtomicBool,
) -> Check<String> {
    let kind = c.kind;
    let w = words(kind);
    let task = json!({"instruction": instruction, "text": text}).to_string();
    let body = body(kind, &model_for(c, model), rules, &task);
    let mut tries = if kind == Kind::DeepSeek { 2 } else { 1 };
    loop {
        tries -= 1;
        // OpenRouter goes through `free` alone, which lets nothing cost anything.
        let r = match kind {
            Kind::OpenRouter => free::ask(c, model, &body, RUN, cancel)?,
            _ => call(c, path(kind), Some(&body), RUN, cancel)?,
        };
        match answer(kind, &r) {
            Some(a) if a.trim().is_empty() && tries > 0 => continue,
            a => return reply(&a.ok_or(w.failed)?),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::catalog::WORKERS;
    use super::*;
    use crate::RULES;
    #[test]
    fn an_old_key_never_meets_a_new_address() {
        use std::cell::Cell;
        for failing in 0..=3 {
            let (key, address, step) = (Cell::new("old"), Cell::new("old"), Cell::new(0));
            let set = |what: &Cell<&'static str>, to| {
                step.set(step.get() + 1);
                if step.get() == failing {
                    return Err("denied".into());
                }
                what.set(to);
                Ok(())
            };
            let done = replace(
                || set(&address, "none"),
                || set(&key, "new"),
                || set(&address, "new"),
            );
            assert_eq!(done.is_err(), failing > 0);
            let (key, address) = (key.get(), address.get());
            assert!(address == "none" || address == key, "{key} at {address}");
            assert!(failing > 0 || address == "new");
        }
    }
    #[test]
    fn fixed_messages_hand_over() {
        for kind in Kind::ALL
            .into_iter()
            .filter(|k| k.door() != crate::Door::App || *k == Kind::AnthropicSignIn)
        {
            let w = words(kind);
            for e in [w.missing, w.refused, w.limit, w.credit, w.offline, w.busy] {
                assert!(e.why.handover(), "{e}");
            }
            assert!(!w.failed.why.handover());
        }
        assert_eq!(words(Kind::Groq).refused.words, "Your Groq key was refused");
        assert!(words(Kind::OpenRouter).missing.words.starts_with("Sign in"));
        assert_eq!(words(Kind::AnthropicSignIn).missing, ant::SIGNED_OUT);
        assert_eq!(
            words(Kind::Anthropic).missing.words,
            "Add your Anthropic key"
        );
    }
    #[test]
    fn the_sign_in_sends_anthropics_request_with_a_token_not_a_key() {
        let signed_in = Kind::AnthropicSignIn;
        assert_eq!(base(signed_in), base(Kind::Anthropic));
        assert_eq!(path(signed_in), "/messages");
        assert_eq!(
            body(signed_in, "claude-haiku-5-5", RULES, "{}"),
            body(Kind::Anthropic, "claude-haiku-5-5", RULES, "{}")
        );
        let r = json!({"content": [{"type": "text", "text": "no"}], "stop_reason": "refusal"});
        assert_eq!(answer(signed_in, &r), None);
        let names =
            |h: Vec<(&'static str, String)>| h.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        let token = headers(signed_in, &Auth::Token("sk-ant-oat01-token".into()));
        assert_eq!(
            token[0],
            ("Authorization", "Bearer sk-ant-oat01-token".into())
        );
        assert_eq!(
            names(token),
            ["Authorization", "anthropic-version", "anthropic-beta"]
        );
        let key = headers(Kind::Anthropic, &Auth::Key("sk-ant-api03-key".into()));
        assert_eq!(key[0], ("x-api-key", "sk-ant-api03-key".into()));
        assert_eq!(names(key), ["x-api-key", "anthropic-version"]);
    }
    #[test]
    fn requests_ask_for_strict_json_only() {
        let b = body(Kind::OpenAi, "gpt-6-luna", RULES, "{}");
        assert_eq!(b["store"], false);
        assert_eq!(b["response_format"]["json_schema"]["strict"], true);
        assert!(b.get("tools").is_none());
        let b = body(Kind::Groq, "llama-4-scout", RULES, "{}");
        assert_eq!(b["response_format"]["type"], "json_object");
        let b = body(Kind::Anthropic, "claude-haiku-5-5", RULES, "{}");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(b["system"], RULES);
        let b = body(Kind::DeepSeek, "deepseek-flash", RULES, "{}");
        assert_eq!(b["response_format"]["type"], "json_object");
        assert_eq!(b["thinking"]["type"], "disabled");
        let b = body(Kind::Xai, "grok-4.7", RULES, "{}");
        assert_eq!(
            (b["store"].clone(), b["instructions"].clone()),
            (json!(false), json!(RULES))
        );
        assert_eq!(b["text"]["format"]["strict"], true);
        assert!(b.get("tools").is_none() && b.get("messages").is_none());
        assert_eq!(path(Kind::Xai), "/responses");
    }
    #[test]
    fn rate_limits_pass_or_last() {
        let w = words(Kind::OpenRouter);
        let r = |b: &str| rate(b.as_bytes(), &w);
        assert_eq!(
            r(r#"{"error":{"message":"Rate limit exceeded: free-models-per-day"}}"#),
            w.limit
        );
        assert_eq!(r(r#"{"error":{"message":"Rate limit exceeded"}}"#), w.busy);
        assert_eq!(r(r#"{"error":{"code":"insufficient_quota"}}"#), w.credit);
        assert_eq!(r("GenerateRequestsPerDayPerProjectPerModel"), w.limit);
        assert_eq!(r(""), w.busy);
        let w = words(Kind::Xai);
        let no_credit = br#"{"error":"Your team doesn't have any credits yet."}"#;
        assert_eq!(refusal(no_credit, &w), w.credit);
        assert_eq!(refusal(b"Incorrect API key provided", &w), w.refused);
    }
    #[test]
    fn answers() {
        let r = json!({"choices": [{"message": {"content": "{\"text\":\"Hi\"}"}}]});
        assert_eq!(answer(Kind::Groq, &r), Some("{\"text\":\"Hi\"}".into()));
        let r = json!({"content": [{"type": "text", "text": "{\"text\":\"Hi\"}"}], "stop_reason": "end_turn"});
        assert_eq!(
            answer(Kind::Anthropic, &r),
            Some("{\"text\":\"Hi\"}".into())
        );
        let r = json!({"content": [{"type": "text", "text": "no"}], "stop_reason": "refusal"});
        assert_eq!(answer(Kind::Anthropic, &r), None);
        let r = json!({"choices": [{"message": {"content": null, "refusal": "no"}}]});
        assert_eq!(answer(Kind::OpenAi, &r), None);
        let r = json!({"output": [
            {"type": "reasoning", "summary": []},
            {"type": "message", "content": [{"type": "output_text", "text": "{\"text\":\"Hi\"}"}]}
        ]});
        assert_eq!(answer(Kind::Xai, &r), Some("{\"text\":\"Hi\"}".into()));
        let r = json!({"output": [{"type": "message", "content": [{"type": "refusal", "refusal": "no"}]}]});
        assert_eq!(answer(Kind::Xai, &r), None);
        let r = json!({"choices": [{"message": {"content": {"text": "Hi"}}}]});
        assert_eq!(
            answer(Kind::Cloudflare, &r),
            Some("{\"text\":\"Hi\"}".into())
        );
    }
    #[test]
    fn services_at_the_users_address() {
        let azure = Place {
            base: "https://r.openai.azure.com/openai/v1".into(),
            model: Some("Rewriter-Prod".into()),
        };
        let c = Client::new(Kind::Azure, "key-0123456789", Some(azure));
        assert_eq!(
            headers(c.kind, &c.auth)[0],
            ("api-key", "key-0123456789".into())
        );
        assert_eq!(model_for(&c, "stale"), "Rewriter-Prod");
        assert_eq!(
            body(Kind::Azure, "Rewriter-Prod", RULES, "{}")["response_format"]["json_schema"]["strict"],
            true
        );
        let cf = Client::new(Kind::Cloudflare, "key-0123456789", None);
        assert_eq!(model_for(&cf, WORKERS[0].0), format!("@{}", WORKERS[0].0));
        assert_eq!(
            body(Kind::Cloudflare, "@x", RULES, "{}")["response_format"]["type"],
            "json_object"
        );
    }
    /// OpenRouter's lists are public, so this needs no account. Each model WheelAI would offer is
    /// looked up again on its own, where every provider that runs it says its price.
    #[test]
    #[ignore = "Reads OpenRouter's lists from the internet"]
    fn live_openrouter_offers_only_free_models() {
        let get = |path: &str| -> Value {
            let url = format!("https://openrouter.ai/api/v1{path}");
            let r = net::request(&url, &[], None, LIST.0, LIST.1, &AtomicBool::new(false)).unwrap();
            assert_eq!(r.status, 200, "{path}");
            serde_json::from_slice(&r.body).unwrap()
        };
        let models = models(Kind::OpenRouter, &get("/models"));
        assert!(!models.is_empty());
        for m in &models {
            let one = get(&format!("/models/{}/endpoints", m.id));
            let providers = one["data"]["endpoints"].as_array().unwrap();
            for p in providers {
                for (what, price) in p["pricing"].as_object().unwrap() {
                    let price = price.as_str().map_or(price.as_f64(), |v| v.parse().ok());
                    assert_eq!(price, Some(0.), "{} {what}", m.id);
                }
            }
            eprintln!("FREE: {} from {} providers", m.id, providers.len());
        }
        eprintln!("AUTO WOULD PICK: {}", crate::cheapest(&models).unwrap().id);
    }
    /// Signs in to OpenRouter with the key kept in memory only, then rewrites with each free model,
    /// with one that's gone and with a paid one, and checks that the account was charged nothing.
    #[test]
    #[ignore = "Opens the browser to sign in to OpenRouter, then uses some of its free uses"]
    fn live_openrouter() {
        let cancel = &AtomicBool::new(false);
        let open = |url: String| {
            let _ = std::process::Command::new("/usr/bin/open")
                .arg(url)
                .status();
        };
        let key = crate::openrouter::key(&open, cancel).unwrap();
        let c = Client::new(Kind::OpenRouter, &key, None);
        let spent = || {
            let d = &call(&c, "/key", None, LIST, cancel).unwrap()["data"];
            (d["usage"].as_f64().unwrap(), d["limit"].clone())
        };
        let before = spent();
        eprintln!("SPENT BEFORE: {}, KEY LIMIT: {}", before.0, before.1);
        let account = read(&c, cancel).unwrap();
        let mut ids: Vec<_> = account.models.iter().map(|m| m.id.clone()).collect();
        eprintln!("SIGNED IN: {}, offered {ids:?}", account.label);
        ids.extend([
            "gone/model:free".into(),
            "openai/gpt-6-luna".into(),
            String::new(),
        ]);
        let instruction = wheelai_core::Preferences::default()
            .instruction("grammar", "")
            .unwrap();
        let text = "Please dont cancel order #123. The deadline are Friday at 9:30 AM.";
        let mut answered = 0;
        for id in &ids {
            let start = std::time::Instant::now();
            let got = rewrite_with(&c, id, RULES, &instruction, text, cancel);
            eprintln!("{id:?} {:.1?}: {got:?}", start.elapsed());
            assert!(free::allowed().is_ok(), "{id} cost something");
            answered += usize::from(got.is_ok());
        }
        // A model that can't be had is passed over for ones that can.
        free::remember(vec!["gone/one:free".into(), "gone/two:free".into()]);
        let got = rewrite_with(&c, "", RULES, &instruction, text, cancel);
        eprintln!("AFTER ALL KNOWN ONES WENT: {got:?}");
        let after = spent();
        eprintln!("SPENT AFTER: {}", after.0);
        assert_eq!(before.0, after.0);
        // Costing nothing isn't enough: it has to work.
        assert!(
            got.is_ok() && answered * 2 > ids.len(),
            "{answered} of {} answered",
            ids.len()
        );
    }
}
