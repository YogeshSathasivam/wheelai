//! AIs reached over their official HTTPS APIs with the user's own key: OpenRouter, Groq, Gemini
//! and OpenAI through the OpenAI-style chat API, Anthropic through its Messages API.
//!
//! Each request carries only the rules, the instruction and the selected text. No tools, files
//! or history. The answer is checked by [`crate::rewrite`] like any other. Provider errors become
//! short, fixed messages; nothing the provider says reaches the screen or a log.
use crate::{Account, Check, Kind, Model, RULES, Usage, cost, keys, net, reply};
use serde_json::{Value, json};
use std::sync::{Mutex, atomic::AtomicBool};

/// OpenRouter's free models, from the last time its list was read: a free model that's busy
/// hands the action to another free one, so the request stays free.
static FREE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What the user reads when this AI can't run an action. Fixed per AI, so no provider text is
/// ever shown.
struct Words {
    missing: &'static str,
    refused: &'static str,
    limit: &'static str,
    credit: &'static str,
    offline: &'static str,
    busy: &'static str,
    failed: &'static str,
}
macro_rules! words {
    ($name:literal, $missing:expr, $refused:expr) => {
        Words {
            missing: $missing,
            refused: $refused,
            limit: concat!($name, " limit reached. Try again later."),
            credit: concat!($name, " is out of credit"),
            offline: concat!($name, " is unreachable. Check your connection."),
            busy: concat!($name, " is busy. Try again soon."),
            failed: concat!($name, " could not finish. Try again."),
        }
    };
    ($name:literal) => {
        words!(
            $name,
            concat!("Add your ", $name, " key"),
            concat!("Your ", $name, " key was refused")
        )
    };
}
fn words(kind: Kind) -> Words {
    match kind {
        Kind::OpenRouter => words!(
            "OpenRouter",
            "Sign in to OpenRouter",
            "Sign in to OpenRouter again"
        ),
        Kind::Groq => words!("Groq"),
        Kind::Gemini => words!("Gemini"),
        Kind::Anthropic => words!("Anthropic"),
        _ => words!("OpenAI"),
    }
}
fn base(kind: Kind) -> &'static str {
    match kind {
        Kind::OpenRouter => "https://openrouter.ai/api/v1",
        Kind::Groq => "https://api.groq.com/openai/v1",
        Kind::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
        Kind::Anthropic => "https://api.anthropic.com/v1",
        _ => "https://api.openai.com/v1",
    }
}
/// The headers that identify the user to the provider, and WheelAI to OpenRouter.
fn headers(kind: Kind, key: &str) -> Vec<(&'static str, String)> {
    match kind {
        Kind::Anthropic => vec![
            ("x-api-key", key.to_string()),
            ("anthropic-version", "2026-10-21".into()),
        ],
        Kind::OpenRouter => vec![
            ("Authorization", format!("Bearer {key}")),
            (
                "HTTP-Referer",
                "https://github.com/YogeshSathasivam/wheelai".into(),
            ),
            ("X-OpenRouter-Title", "WheelAI".into()),
        ],
        _ => vec![("Authorization", format!("Bearer {key}"))],
    }
}
/// Calls the API and returns the JSON of a successful reply, or the AI's fixed message.
fn call(
    kind: Kind,
    key: &str,
    path: &str,
    body: Option<&Value>,
    (seconds, limit): (u64, usize),
    cancel: &AtomicBool,
) -> Check<Value> {
    let w = words(kind);
    let h = headers(kind, key);
    let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let url = format!("{}{path}", base(kind));
    let r = match net::request(&url, &h, body, seconds, limit, cancel) {
        Err(net::OFFLINE) => return Err(w.offline),
        r => r?,
    };
    match r.status {
        200..=299 => serde_json::from_slice(&r.body).map_err(|_| w.failed),
        401 | 403 => Err(w.refused),
        402 => Err(w.credit),
        429 => Err(rate(&r.body, &w)),
        500..=599 => Err(w.busy),
        _ => Err(w.failed),
    }
}
/// A 429 is a daily quota or used-up credit, which lasts, or a per-minute limit, which passes.
/// The reply is only searched for these words; it's never shown or logged.
fn rate(body: &[u8], w: &Words) -> &'static str {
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

/// Whether this model can rewrite text with a strict JSON answer, by its id.
fn offered(kind: Kind, id: &str) -> bool {
    let has = |words: &[&str]| words.iter().any(|w| id.contains(w));
    match kind {
        Kind::Groq => !has(&[
            "whisper", "tts", "guard", "orpheus", "playai", "distil", "compound",
        ]),
        Kind::Gemini => {
            id.starts_with("gemini")
                && !has(&[
                    "embedding",
                    "image",
                    "tts",
                    "live",
                    "audio",
                    "robotics",
                    "computer-use",
                ])
        }
        Kind::OpenAi => {
            id.starts_with("gpt-")
                && !id.starts_with("gpt-3")
                && id != "gpt-4"
                && !id.starts_with("gpt-4-")
                && !has(&[
                    "audio",
                    "realtime",
                    "image",
                    "transcribe",
                    "tts",
                    "search",
                    "instruct",
                    "codex",
                ])
        }
        Kind::Anthropic => id.starts_with("claude-") && !has(&["claude-2", "claude-3"]),
        _ => true,
    }
}
/// Groq models that support strict JSON answers; others are asked for plain JSON.
fn strict(kind: Kind, id: &str) -> bool {
    kind != Kind::Groq || matches!(id, "openai/gpt-oss-20b" | "openai/gpt-oss-120b")
}
/// The models this key can use, from the provider's own list.
fn models(kind: Kind, list: &Value) -> Vec<Model> {
    let Some(data) = list["data"].as_array() else {
        return vec![];
    };
    let mut models: Vec<(f64, Model)> = data
        .iter()
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            let id = id.strip_prefix("models/").unwrap_or(id);
            if !wheelai_core::model_id(id) || id.is_empty() || !offered(kind, id) {
                return None;
            }
            let name = m["display_name"]
                .as_str()
                .or(m["name"].as_str())
                .filter(|n| !n.is_empty() && n.len() <= 80)
                .unwrap_or(id);
            let mut model = Model {
                id: id.into(),
                name: name.into(),
                detail: String::new(),
                cost: cost(id),
                efforts: vec![],
            };
            let mut price = 0.;
            if kind == Kind::OpenRouter {
                let text = |v: &Value| v.as_array().is_none_or(|a| a.iter().any(|x| x == "text"));
                let params = m["supported_parameters"].as_array()?;
                if !params.iter().any(|p| p == "structured_outputs")
                    || !text(&m["architecture"]["input_modalities"])
                    || !text(&m["architecture"]["output_modalities"])
                {
                    return None;
                }
                // Dollars per million tokens sent.
                price = m["pricing"]["prompt"].as_str()?.parse::<f64>().ok()? * 1e6;
                if price < 0. {
                    return None;
                }
                model.cost = match price {
                    p if p < 1. => 0,
                    p if p < 5. => 1,
                    p if p < 15. => 2,
                    _ => 3,
                };
                model.detail = if id.ends_with(":free") {
                    "Free".into()
                } else {
                    format!("${price:.2} per million tokens sent")
                };
            } else if kind == Kind::Groq {
                model.cost = u8::from(id.contains("120b") || id.contains("70b"));
            }
            Some((price, model))
        })
        .collect();
    // OpenRouter offers hundreds: free ones first, then the cheapest, a page's worth.
    if kind == Kind::OpenRouter {
        models.sort_by(|a, b| a.0.total_cmp(&b.0));
        models.truncate(60);
    }
    models.into_iter().map(|(_, m)| m).collect()
}
/// The key's plan and models. OpenRouter also says how many free uses are left today.
fn read(kind: Kind, key: &str, cancel: &AtomicBool) -> Check<Account> {
    let mut label = format!("Key ending {}", keys::tail(key));
    let mut usage = None;
    if kind == Kind::OpenRouter {
        let info = call(kind, key, "/key", None, LIST, cancel)?;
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
                    });
            } else {
                label = "Free account".into();
            }
        }
    }
    let list = call(kind, key, "/models", None, LIST, cancel)?;
    let models = models(kind, &list);
    if models.is_empty() {
        return Err(words(kind).failed);
    }
    if kind == Kind::OpenRouter {
        let free = models.iter().filter(|m| m.id.ends_with(":free"));
        if let Ok(mut f) = FREE.lock() {
            *f = free.map(|m| m.id.clone()).collect()
        }
        // The free uses come back at midnight UTC.
        if let Some(u) = usage.as_mut() {
            let now = crate::now();
            u.resets_at = Some(now - now % 86_400 + 86_400)
        }
    }
    Ok(Account {
        label,
        models,
        usage,
    })
}
pub fn account(kind: Kind, cancel: &AtomicBool) -> Check<Account> {
    let key = keys::load(kind.id()).ok_or(words(kind).missing)?;
    read(kind, &key, cancel)
}
/// Checks a pasted key by reading its models, and saves it only if the provider accepts it.
pub fn add_key(kind: Kind, key: &str, cancel: &AtomicBool) -> Check<Account> {
    let key = key.trim();
    if !keys::valid(key) {
        return Err("That doesn't look like a key");
    }
    let account = read(kind, key, cancel)?;
    keys::save(kind.id(), key)?;
    Ok(account)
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
/// A free OpenRouter model and up to two other free ones to try if it's busy. A paid model gets
/// none, so a request never moves to a different price.
fn fallbacks(model: &str, free: &[String]) -> Vec<String> {
    if !model.ends_with(":free") {
        return vec![];
    }
    let others = free.iter().filter(|m| *m != model && m.ends_with(":free"));
    std::iter::once(model.to_string())
        .chain(others.take(2).cloned())
        .collect()
}
/// The request body for this AI.
fn body(kind: Kind, model: &str, task: &str) -> Value {
    if kind == Kind::Anthropic {
        return json!({
            "model": model,
            "max_tokens": 8192,
            "system": RULES,
            "messages": [{"role": "user", "content": task}],
            "output_config": {"format": {"type": "json_schema", "schema": schema()}}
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
            {"role": "system", "content": RULES},
            {"role": "user", "content": task}
        ],
        "response_format": format
    });
    match kind {
        // Don't keep a copy for the dashboard.
        Kind::OpenAi => b["store"] = json!(false),
        // A provider that would ignore the strict answer format is skipped, not used.
        Kind::OpenRouter => {
            b["provider"] = json!({"require_parameters": true});
            let free = FREE.lock().map(|f| f.clone()).unwrap_or_default();
            let models = fallbacks(model, &free);
            if models.len() > 1 {
                b["models"] = json!(models)
            }
        }
        _ => {}
    }
    b
}
/// The answer's text, from either API's reply.
fn answer(kind: Kind, r: &Value) -> Option<&str> {
    if kind == Kind::Anthropic {
        if r["stop_reason"] == "refusal" {
            return None;
        }
        return r["content"]
            .as_array()?
            .iter()
            .find(|c| c["type"] == "text")?["text"]
            .as_str();
    }
    r["choices"][0]["message"]["content"].as_str()
}
/// Rewrites with the user's key and returns the checked `text` of the answer.
pub fn rewrite(
    kind: Kind,
    model: &str,
    instruction: &str,
    text: &str,
    cancel: &AtomicBool,
) -> Check<String> {
    let w = words(kind);
    let key = keys::load(kind.id()).ok_or(w.missing)?;
    let task = json!({"instruction": instruction, "text": text}).to_string();
    let r = call(
        kind,
        &key,
        if kind == Kind::Anthropic {
            "/messages"
        } else {
            "/chat/completions"
        },
        Some(&body(kind, model, &task)),
        RUN,
        cancel,
    )?;
    reply(answer(kind, &r).ok_or(w.failed)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_messages_hand_over() {
        for kind in [
            Kind::OpenRouter,
            Kind::Groq,
            Kind::Gemini,
            Kind::OpenAi,
            Kind::Anthropic,
        ] {
            let w = words(kind);
            for e in [w.missing, w.refused, w.limit, w.credit, w.offline, w.busy] {
                assert!(crate::handover(e), "{e}");
            }
            assert!(!crate::handover(w.failed));
        }
        assert_eq!(words(Kind::Groq).refused, "Your Groq key was refused");
        assert!(words(Kind::OpenRouter).missing.starts_with("Sign in"));
    }
    #[test]
    fn catalogs() {
        let list = json!({"data": [
            {"id": "gpt-6-luna"}, {"id": "gpt-4"}, {"id": "gpt-6-audio"}, {"id": "dall-e-3"},
            {"id": "gpt-6.3-astra"}, {"id": "gpt-6-luna\" --x"}
        ]});
        let ids: Vec<_> = models(Kind::OpenAi, &list)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["gpt-6-luna", "gpt-6.3-astra"]);
        let list = json!({"data": [
            {"id": "models/gemini-4-flash"}, {"id": "models/gemini-embedding-2"}
        ]});
        assert_eq!(models(Kind::Gemini, &list)[0].id, "gemini-4-flash");
        let list = json!({"data": [
            {"id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5"},
            {"id": "claude-3-haiku-20240307"}
        ]});
        let m = models(Kind::Anthropic, &list);
        assert_eq!(
            (m.len(), m[0].name.as_str(), m[0].cost),
            (1, "Claude Haiku 5.5", 0)
        );
        let list = json!({"data": [
            {"id": "openai/gpt-oss-120b", "supported_parameters": ["structured_outputs"],
             "pricing": {"prompt": "0.0000001"}},
            {"id": "qwen/qwen3.8-27b:free", "name": "Qwen 3.8 (free)",
             "supported_parameters": ["structured_outputs", "response_format"],
             "architecture": {"input_modalities": ["text"], "output_modalities": ["text"]},
             "pricing": {"prompt": "0"}},
            {"id": "x/image:free", "supported_parameters": ["structured_outputs"],
             "architecture": {"output_modalities": ["image"]}, "pricing": {"prompt": "0"}},
            {"id": "x/loose", "supported_parameters": ["response_format"],
             "pricing": {"prompt": "0"}}
        ]});
        let m = models(Kind::OpenRouter, &list);
        let ids: Vec<_> = m.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["qwen/qwen3.8-27b:free", "openai/gpt-oss-120b"]);
        assert_eq!(m[0].detail, "Free");
        assert_eq!(Kind::OpenRouter.billing(&m[0].id), crate::Billing::Free);
        assert_eq!(crate::cheapest(&m).unwrap().id, "qwen/qwen3.8-27b:free");
    }
    #[test]
    fn requests_ask_for_strict_json_only() {
        let b = body(Kind::OpenAi, "gpt-6-luna", "{}");
        assert_eq!(b["store"], false);
        assert_eq!(b["response_format"]["json_schema"]["strict"], true);
        assert!(b.get("tools").is_none());
        let b = body(Kind::Groq, "llama-4-scout", "{}");
        assert_eq!(b["response_format"]["type"], "json_object");
        let b = body(Kind::OpenRouter, "a/b:free", "{}");
        assert_eq!(b["provider"]["require_parameters"], true);
        let b = body(Kind::Anthropic, "claude-haiku-5-5", "{}");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(b["system"], RULES);
    }
    #[test]
    fn free_models_fall_back_to_free_ones() {
        let free: Vec<String> = ["a:free", "b:free", "c:free", "d:free"]
            .map(Into::into)
            .into();
        assert_eq!(fallbacks("b:free", &free), ["b:free", "a:free", "c:free"]);
        assert!(fallbacks("paid/model", &free).is_empty());
        assert_eq!(fallbacks("x:free", &[]), ["x:free"]);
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
    }
    #[test]
    fn answers() {
        let r = json!({"choices": [{"message": {"content": "{\"text\":\"Hi\"}"}}]});
        assert_eq!(answer(Kind::Groq, &r), Some("{\"text\":\"Hi\"}"));
        let r = json!({"content": [{"type": "text", "text": "{\"text\":\"Hi\"}"}], "stop_reason": "end_turn"});
        assert_eq!(answer(Kind::Anthropic, &r), Some("{\"text\":\"Hi\"}"));
        let r = json!({"content": [{"type": "text", "text": "no"}], "stop_reason": "refusal"});
        assert_eq!(answer(Kind::Anthropic, &r), None);
        let r = json!({"choices": [{"message": {"content": null, "refusal": "no"}}]});
        assert_eq!(answer(Kind::OpenAi, &r), None);
    }
}
