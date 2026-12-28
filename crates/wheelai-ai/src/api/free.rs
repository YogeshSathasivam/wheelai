//! OpenRouter without a bill. WheelAI uses only its free models, which come and go, so what's free
//! is read again every day, and before an action when the last reading is older. Should a model
//! stop being free in between, four things each keep the action from costing anything:
//!
//! 1. Only a model on the latest list, priced at nothing in every way, is ever asked for.
//! 2. Every request says the most it may cost is nothing, and turns web search off.
//! 3. The key a sign-in creates is suggested a limit of one cent (`openrouter`).
//! 4. An answer that reports a cost ends WheelAI's use of OpenRouter until the next sign-in.
use super::{Client, LIST, Why, call, catalog, judge, net, path, send, words};
use crate::{Check, Fault, Kind};
use serde_json::{Value, json};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

/// How long a reading of the free models holds, in seconds.
pub const DAY: u64 = 86_400;
/// How many models one request may name: the first that can answers.
const AT_ONCE: usize = 3;
pub(super) const NONE_FREE: Fault =
    Why::Limit.say("OpenRouter has no free models right now. Try again later.");
pub(super) const CHARGED: Fault =
    Why::NoCredit.say("OpenRouter charged for a free model, so WheelAI stopped using it");

/// The free models, best first, and when they were read (Unix seconds).
static FREE: Mutex<(Vec<String>, u64)> = Mutex::new((Vec::new(), 0));
/// Whether an answer cost something.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// Whether OpenRouter may be used: no answer has cost anything since the last sign-in.
pub(super) fn allowed() -> Check<()> {
    if STOPPED.load(Ordering::Acquire) {
        return Err(CHARGED);
    }
    Ok(())
}
/// A new sign-in starts afresh.
pub(crate) fn allow() {
    STOPPED.store(false, Ordering::Release)
}
/// Whether a model on OpenRouter's list is free: named so, and every price it has is nothing.
/// A price that can't be read isn't free.
pub(super) fn is_free(model: &Value) -> bool {
    let nothing = |v: &Value| {
        let price = v.as_str().map_or(v.as_f64(), |s| s.parse().ok());
        price == Some(0.)
    };
    model["id"].as_str().is_some_and(named_free)
        && model["pricing"].as_object().is_some_and(|p| {
            p.contains_key("prompt") && p.contains_key("completion") && p.values().all(nothing)
        })
}
/// Whether an id is one of OpenRouter's free variants. Its `~` names stand for whichever model is
/// latest, so they're left out: what they mean can change under a request.
pub(super) fn named_free(id: &str) -> bool {
    id.ends_with(":free") && !id.starts_with('~')
}
/// Whether an id names a model of under eight billion parameters, too small to rewrite well.
pub(super) fn small(id: &str) -> bool {
    id.split(['-', '/', ':', '_'])
        .filter_map(|w| w.strip_suffix('b')?.parse::<f64>().ok())
        .any(|billions| billions < 8.)
}
pub(super) fn remember(models: Vec<String>) {
    if let Ok(mut f) = FREE.lock() {
        *f = (models, crate::now())
    }
}
/// The free models as last read, unless that was over a day ago.
fn recent(now: u64) -> Option<Vec<String>> {
    let f = FREE.lock().ok()?;
    let fresh = now.checked_sub(f.1).is_some_and(|age| age < DAY);
    (fresh && !f.0.is_empty()).then(|| f.0.clone())
}
/// Reads the free models from OpenRouter now.
fn reread(c: &Client, cancel: &AtomicBool) -> Check<Vec<String>> {
    let list = call(c, "/models", None, LIST, cancel)?;
    let free: Vec<String> = catalog::models(Kind::OpenRouter, &list)
        .into_iter()
        .map(|m| m.id)
        .collect();
    remember(free.clone());
    Ok(free)
}
/// Which free models to ask, in order: `chosen` while it's still free, then the others.
fn order(chosen: &str, free: &[String], tried: &[String]) -> Vec<String> {
    let chosen = free.iter().filter(|m| *m == chosen);
    let others = free.iter().filter(|m| *m != chosen_id(chosen.clone()));
    chosen
        .clone()
        .chain(others)
        .filter(|m| named_free(m) && !tried.contains(m))
        .take(AT_ONCE)
        .cloned()
        .collect()
}
fn chosen_id<'a>(mut chosen: impl Iterator<Item = &'a String>) -> &'a str {
    chosen.next().map_or("", String::as_str)
}
/// Makes a request one that can't cost anything: only free models, at no more than nothing, and
/// without web search, which an account may have switched on for every request. OpenRouter's other
/// paid extras are in beta and want more than a word to turn off (it refuses the whole request);
/// for someone who switched one on, the key's limit and [`settle`] stand guard.
fn guard(body: &Value, models: &[String]) -> Value {
    let mut b = body.clone();
    b["model"] = json!(models[0]);
    b["models"] = json!(models);
    b["provider"] = json!({
        // A provider that would ignore the strict answer format is skipped, not used.
        "require_parameters": true,
        "max_price": {"prompt": 0, "completion": 0, "request": 0}
    });
    b["plugins"] = json!([{"id": "web", "enabled": false}]);
    b
}
/// Whether an answer cost anything.
fn charged(reply: &Value) -> bool {
    reply["usage"]["cost"].as_f64().is_some_and(|c| c > 0.)
}
/// Whether the models asked for can't answer, though others may: they're gone, no longer free, or
/// their providers are down or busy. The account's own limit would stop the others too. The reply
/// is only searched for these words; it's never shown or logged.
fn elsewhere(r: &net::Response) -> bool {
    match r.status {
        400 | 404 | 502 | 503 => true,
        429 => String::from_utf8_lossy(&r.body).contains("upstream"),
        _ => false,
    }
}
/// Asks a free model for the answer. When those asked can't give one, what's free is read again
/// and others are asked, once.
pub(super) fn ask(
    c: &Client,
    chosen: &str,
    body: &Value,
    limits: (u64, usize),
    cancel: &AtomicBool,
) -> Check<Value> {
    allowed()?;
    let known = recent(crate::now());
    let mut free = match known {
        Some(free) => free,
        None => reread(c, cancel)?,
    };
    let mut tried: Vec<String> = vec![];
    loop {
        let models = order(chosen, &free, &tried);
        if models.is_empty() {
            return Err(if tried.is_empty() {
                NONE_FREE
            } else {
                words(c.kind).busy
            });
        }
        let r = send(c, path(c.kind), Some(&guard(body, &models)), limits, cancel)?;
        if elsewhere(&r) && tried.is_empty() {
            tried = models;
            free = reread(c, cancel)?;
            continue;
        }
        return settle(c, r);
    }
}
/// The answer, unless it cost something: then OpenRouter isn't used again.
fn settle(c: &Client, r: net::Response) -> Check<Value> {
    let reply = judge(c, r)?;
    if charged(&reply) {
        STOPPED.store(true, Ordering::Release);
        return Err(CHARGED);
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn free_means_every_price_is_nothing() {
        let model = |id: &str, pricing: Value| json!({"id": id, "pricing": pricing});
        let nothing = json!({"prompt": "0", "completion": "0", "request": "0"});
        assert!(is_free(&model("a/b:free", nothing.clone())));
        for (id, pricing) in [
            // Named free, but it isn't, or not any more.
            (
                "a/b:free",
                json!({"prompt": "0.0000001", "completion": "0"}),
            ),
            (
                "a/b:free",
                json!({"prompt": "0", "completion": "0.0000001"}),
            ),
            (
                "a/b:free",
                json!({"prompt": "0", "completion": "0", "request": "0.04"}),
            ),
            (
                "a/b:free",
                json!({"prompt": "0", "completion": "0", "web_search": "0.01"}),
            ),
            // Prices that vary, are missing or can't be read.
            ("a/b:free", json!({"prompt": "-1", "completion": "-1"})),
            ("a/b:free", json!({"prompt": "0"})),
            ("a/b:free", json!({"prompt": "0", "completion": "free"})),
            ("a/b:free", Value::Null),
            // Priced at nothing but not a free variant, and a name that can move.
            ("a/b", nothing.clone()),
            ("openrouter/auto", nothing.clone()),
            ("~a/latest:free", nothing),
        ] {
            assert!(!is_free(&model(id, pricing.clone())), "{id} {pricing}");
        }
    }
    #[test]
    fn a_model_that_stopped_being_free_is_never_asked_for() {
        let free = ids(&["a:free", "b:free", "c:free", "d:free"]);
        assert_eq!(order("b:free", &free, &[]), ["b:free", "a:free", "c:free"]);
        // Gone from the list, paid, or none chosen: Auto takes over.
        for chosen in ["gone:free", "paid/model", ""] {
            assert_eq!(order(chosen, &free, &[]), ["a:free", "b:free", "c:free"]);
        }
        // The second try leaves out the first's.
        assert_eq!(
            order("b:free", &free, &ids(&["b:free", "a:free", "c:free"])),
            ["d:free"]
        );
        assert!(order("a:free", &[], &[]).is_empty());
        // Even a list gone wrong lets no paid model through.
        assert!(order("paid/model", &ids(&["paid/model", "~x:free"]), &[]).is_empty());
    }
    #[test]
    fn every_request_is_capped_at_nothing() {
        let body = super::super::body(Kind::OpenRouter, "paid/model", crate::RULES, "{}");
        let b = guard(&body, &ids(&["a:free", "b:free"]));
        assert_eq!(
            (&b["model"], &b["models"]),
            (&json!("a:free"), &json!(["a:free", "b:free"]))
        );
        assert_eq!(
            b["provider"]["max_price"],
            json!({"prompt": 0, "completion": 0, "request": 0})
        );
        assert_eq!(b["provider"]["require_parameters"], true);
        assert_eq!(b["plugins"], json!([{"id": "web", "enabled": false}]));
        assert!(b.get("tools").is_none() && !b.to_string().contains("paid/model"));
    }
    #[test]
    fn a_cost_is_noticed() {
        for (usage, cost) in [
            (json!({"cost": 0}), false),
            (json!({"cost": 0.0}), false),
            (json!({}), false),
            (json!({"cost": 0.000001}), true),
        ] {
            assert_eq!(charged(&json!({"usage": usage})), cost);
        }
    }
    /// The one test that uses what's kept between requests, so nothing else changes it meanwhile.
    #[test]
    fn a_reading_holds_for_a_day_and_a_charge_until_the_next_sign_in() {
        remember(ids(&["a:free"]));
        let now = crate::now();
        assert_eq!(recent(now), Some(ids(&["a:free"])));
        assert_eq!(recent(now + DAY - 5), Some(ids(&["a:free"])));
        assert_eq!(recent(now + DAY + 5), None);
        // A clock set back doesn't make an old reading last.
        assert_eq!(recent(now - 60), None);
        remember(vec![]);
        assert_eq!(recent(now), None);

        let c = Client::new(Kind::OpenRouter, "sk-or-test-0123456789", None);
        let reply = |cost: f64| net::Response {
            status: 200,
            body: json!({"usage": {"cost": cost}}).to_string().into_bytes(),
        };
        assert!(settle(&c, reply(0.)).is_ok() && allowed().is_ok());
        assert_eq!(settle(&c, reply(0.0001)), Err(CHARGED));
        // Nothing more is asked, whatever the model: this fails before any request.
        let asked = ask(&c, "a:free", &json!({}), (1, 1), &AtomicBool::new(false));
        assert_eq!(asked, Err(CHARGED));
        assert!(CHARGED.why.handover());
        allow();
        assert!(allowed().is_ok());
    }
    #[test]
    fn others_are_asked_when_these_cant_answer() {
        let says = |status, body: &str| {
            elsewhere(&net::Response {
                status,
                body: body.as_bytes().to_vec(),
            })
        };
        assert!(says(404, "") && says(503, ""));
        assert!(says(
            429,
            r#"{"error":{"metadata":{"limit_source":"upstream_provider_shared_pool"}}}"#
        ));
        // The account's own limits, a refused key and an empty balance hold for every model.
        assert!(!says(
            429,
            r#"{"error":{"message":"Rate limit exceeded: free-models-per-day"}}"#
        ));
        assert!(!says(401, "") && !says(402, "") && !says(200, ""));
    }
    #[test]
    fn tiny_models_go_last() {
        assert!(small("liquid/lfm-3-1.7b:free") && small("x/y-3b-instruct:free"));
        assert!(!small("google/gemma-4-31b-it:free") && !small("z-ai/glm-5.3:free"));
    }
}
