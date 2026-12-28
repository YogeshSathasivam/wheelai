//! A ChatGPT plan without the Codex CLI, through OpenAI's "Sign in with ChatGPT" for open-source
//! apps (<https://developers.openai.com/siwc/token-sharing-open-source>). `Kind::Codex` is the other
//! way to the same plan, through its CLI.
//!
//! What's saved, in the key safe, is only what a new access token takes: the ID OpenAI gave this
//! sign-in, a random name for this computer, and the renewal token. Who signed in isn't kept.
//! OpenAI replaces the renewal token each time it's used, so a renewal always runs to its end,
//! one at a time, whatever became of the action that wanted it: a replacement lost on the way
//! would sign the person out.
use super::*;
use crate::loopback::{Loopback, base64url, encode, random};
use sha2::{Digest, Sha256};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};

const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const REVOKE: &str = "https://auth.openai.com/api/accounts/oauth/revoke";
const API: &str = "https://api.openai.com/v1";
/// The permission to use the person's plan. A sign-in without it is no use here.
const PLAN: &str = "chatgpt.tokens.use.direct";
const CALLBACK: &str = "/auth/callback";
/// Its name in the key safe. Tests have their own, so they never touch a person's sign-in.
const ID: &str = if cfg!(test) {
    "test-chatgpt"
} else {
    Kind::ChatGpt.id()
};
/// How long before it expires an access token is replaced, in seconds.
const EARLY: u64 = 120;
/// How far this computer's clock may be ahead of OpenAI's, in seconds.
const SLOW_CLOCK: u64 = 300;
/// Never cancelled: for requests that must run to their end.
static NEVER: AtomicBool = AtomicBool::new(false);

const FAILED: Fault = Why::Unfinished.say("ChatGPT sign-in did not finish");
const DECLINED: Fault = Why::Unfinished.say("ChatGPT sign-in wasn't approved");
const SIGNED_OUT: Fault = Why::SignedOut.say("Sign in to ChatGPT");
const AGAIN: Fault = Why::SignedOut.say("Sign in with ChatGPT again");
const REFUSED: Fault =
    Why::NoCredit.say("ChatGPT doesn't allow this account's plan here. Try another AI.");
const LIMIT: Fault = Why::Limit.say("ChatGPT usage limit reached. Try again later.");
const BUSY: Fault = Why::Busy.say("ChatGPT is busy. Wait a minute, then try again.");
const OFFLINE: Fault = Why::Unreachable.say("ChatGPT is unreachable. Check your connection.");
const UNFINISHED: Fault = Why::Unfinished.say("ChatGPT could not finish. Try again.");

/// What a new access token takes.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Saved {
    client: String,
    host: String,
    refresh: String,
}
/// An access token and when it expires, in Unix seconds.
type Access = (String, u64);
struct Now {
    /// Whether the key safe was looked in since launch.
    read: bool,
    saved: Option<Saved>,
    access: Option<Access>,
    /// Goes up with each sign-in and removal, so a renewal that ends after one isn't kept.
    turn: u64,
}
static NOW: Mutex<Now> = Mutex::new(Now {
    read: false,
    saved: None,
    access: None,
    turn: 0,
});
/// Held through a renewal, so two never use the same renewal token.
static RENEWING: Mutex<()> = Mutex::new(());

fn now_in() -> MutexGuard<'static, Now> {
    let mut n = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    if !n.read {
        n.read = true;
        n.saved = keys::load_sign_in(ID).and_then(|l| serde_json::from_str(&l).ok());
    }
    n
}
fn store(s: &Saved) -> Check<()> {
    let line = serde_json::to_string(s).map_err(|_| FAILED)?;
    keys::save_sign_in(ID, &line)
}
/// Whether someone is signed in.
#[cfg(test)]
fn saved() -> bool {
    now_in().saved.is_some()
}
/// Deletes the sign-in from this computer, then ends it at OpenAI in the background.
pub fn forget() -> Check<()> {
    let mut n = now_in();
    keys::forget(ID)?;
    let gone = n.saved.take();
    n.access = None;
    n.turn += 1;
    if let Some(s) = gone {
        thread::spawn(move || revoke(&s));
    }
    Ok(())
}
/// Ends a sign-in at OpenAI, with a few tries. Left alone, it would end by itself in 30 days.
fn revoke(s: &Saved) {
    let body = form(&[
        ("token", &s.refresh),
        ("token_type_hint", "refresh_token"),
        ("client_id", &s.client),
    ]);
    for wait in [0, 2, 10] {
        thread::sleep(Duration::from_secs(wait));
        if net::post_form(REVOKE, &body, 20, 64 << 10, &NEVER).is_ok_and(|r| r.status < 500) {
            return;
        }
    }
}

fn form(fields: &[(&str, &str)]) -> String {
    let pairs = fields.iter().map(|(k, v)| format!("{k}={}", encode(v)));
    pairs.collect::<Vec<_>>().join("&")
}
fn decode(s: &str) -> Option<String> {
    let s = s.replace('+', " ");
    let mut parts = s.split('%');
    let mut out = parts.next()?.as_bytes().to_vec();
    for part in parts {
        out.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        out.extend(&part.as_bytes()[2..])
    }
    String::from_utf8(out).ok()
}
fn unbase64url(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut bits, mut held) = (vec![], 0u32, 0);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | v as u32;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8)
        }
    }
    Some(out)
}
/// An error's code, from OAuth's bare word or the API's object. It's only compared, never shown.
fn code(v: &Value) -> &str {
    let e = &v["error"];
    e.as_str()
        .or(e["code"].as_str())
        .or(v["code"].as_str())
        .unwrap_or_default()
}

/// What the browser came back with.
#[derive(Debug, PartialEq)]
enum Back {
    Code { code: String, client: String },
    Denied,
}
/// Reads the browser's request. One without this attempt's `state` isn't ours.
fn back(line: &str, state: &str, issued: Option<&str>) -> Option<Back> {
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let (path, query) = target.split_once('?')?;
    let get = |name: &str| {
        let mut pairs = query.split('&').filter_map(|p| p.split_once('='));
        decode(pairs.find(|(k, _)| *k == name)?.1)
    };
    if path != CALLBACK || get("state")? != state {
        return None;
    }
    if get("error").is_some() {
        return Some(Back::Denied);
    }
    Some(Back::Code {
        code: get("code")?,
        // A return may leave it out.
        client: get("client_id").or(issued.map(str::to_string))?,
    })
}
/// A name for this computer, which OpenAI takes as a random UUID. It says nothing about it.
fn host() -> Check<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|_| FAILED)?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h: String = b.iter().map(|b| format!("{b:02x}")).collect();
    let parts = [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]];
    Ok(format!("urn:uuid:{}", parts.join("-")))
}

/// Signs in with the browser and saves it. An earlier sign-in stays until this one works.
pub fn sign_in(open: &dyn Fn(String), cancel: &AtomicBool) -> Check<()> {
    let (new, access) = browser(open, cancel)?;
    // Whether this account may be used at all, before it takes an earlier one's place.
    let usable = models(&access.0, cancel).and_then(|_| match cancel.load(Ordering::Acquire) {
        true => Err(CANCELLED),
        false => Ok(()),
    });
    let kept = usable.and_then(|()| {
        let mut n = now_in();
        store(&new)?;
        n.turn += 1;
        n.access = Some(access);
        Ok(n.saved.replace(new.clone()))
    });
    match kept {
        // Under the same ID, ending the earlier one could end this one too.
        Ok(Some(old)) if old.client != new.client => {
            thread::spawn(move || revoke(&old));
            Ok(())
        }
        Ok(_) => Ok(()),
        Err(e) => {
            thread::spawn(move || revoke(&new));
            Err(e)
        }
    }
}
/// The browser part. A code OpenAI wouldn't take gets one more try with the ID it just gave, as
/// its docs say to do.
fn browser(open: &dyn Fn(String), cancel: &AtomicBool) -> Check<(Saved, Access)> {
    let (host, mut issued) = (host()?, None);
    match attempt(&host, &mut issued, open, cancel) {
        Err(e) if e == FAILED && issued.is_some() => attempt(&host, &mut issued, open, cancel),
        r => r,
    }
}
/// One try: a new registration, or a return with the ID `issued` before.
fn attempt(
    host: &str,
    issued: &mut Option<String>,
    open: &dyn Fn(String),
    cancel: &AtomicBool,
) -> Check<(Saved, Access)> {
    let (verifier, state, nonce) = (random(32)?, random(24)?, random(24)?);
    let page = Loopback::open()?;
    let redirect = format!("http://127.0.0.1:{}{CALLBACK}", page.port);
    let scope = format!("openid profile email offline_access resource.invoke {PLAN}");
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    let mut fields = match issued.as_deref() {
        Some(id) => vec![("client_id", id)],
        None => vec![
            ("client_id", "dynamic_agent_client"),
            ("agent_name_hint", "WheelAI"),
        ],
    };
    fields.extend([
        ("ext_agent_host_id", host),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        ("scope", &scope),
        ("resource", API),
        ("state", &state),
        ("nonce", &nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge.as_str()),
    ]);
    open(format!("{AUTHORIZE}?{}", form(&fields)));
    let read = |line: &str| {
        let words = |b: &Back| match b {
            Back::Code { .. } => "Signed in. You can close this tab and go back to WheelAI.",
            Back::Denied => "Not signed in. You can close this tab and go back to WheelAI.",
        };
        back(line, &state, issued.as_deref()).map(|b| {
            let words = words(&b);
            (b, words)
        })
    };
    let (code, client) = match page.wait(read, cancel)?.ok_or(FAILED)? {
        Back::Code { code, client } => (code, client),
        Back::Denied => return Err(DECLINED),
    };
    if issued.as_ref().is_some_and(|i| *i != client) {
        return Err(FAILED);
    }
    *issued = Some(client.clone());
    let body = form(&[
        ("grant_type", "authorization_code"),
        ("client_id", &client),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", &redirect),
        ("resource", API),
    ]);
    let r = net::post_form(TOKEN, &body, 30, 64 << 10, &NEVER).map_err(offline)?;
    if r.status != 200 {
        return Err(FAILED);
    }
    let t: Value = serde_json::from_slice(&r.body).map_err(|_| FAILED)?;
    if !ours(&t, &client, &nonce) {
        return Err(FAILED);
    }
    let (access, refresh) = tokens(&t).ok_or(FAILED)?;
    let saved = Saved {
        client,
        host: host.into(),
        refresh,
    };
    // Signed in, but without leave to use the plan.
    if !t["scope"]
        .as_str()
        .is_some_and(|s| s.split(' ').any(|s| s == PLAN))
    {
        revoke(&saved);
        return Err(REFUSED);
    }
    Ok((saved, access))
}
/// Whether the ID token answers this very sign-in. It came straight from OpenAI over HTTPS, which
/// OpenID Connect takes in place of checking its signature (Core 1.0, 3.1.3.7), and nothing in
/// WheelAI goes by who it says signed in.
fn ours(t: &Value, client: &str, nonce: &str) -> bool {
    let claims = || {
        let body = t["id_token"].as_str()?.split('.').nth(1)?;
        serde_json::from_slice::<Value>(&unbase64url(body)?).ok()
    };
    claims().is_some_and(|c| {
        let aud = &c["aud"];
        let to_us = |v: &Value| v == client;
        c["nonce"] == nonce
            && c["iss"] == "https://auth.openai.com"
            && c["exp"].as_u64().is_some_and(|e| e + SLOW_CLOCK > now())
            && (to_us(aud) || aud.as_array().is_some_and(|a| a.iter().any(to_us)))
    })
}
/// The access token and the renewal token in OpenAI's reply.
fn tokens(t: &Value) -> Option<(Access, String)> {
    let get = |k: &str| t[k].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let until = now() + t["expires_in"].as_u64()?;
    Some(((get("access_token")?, until), get("refresh_token")?))
}
fn offline(e: Fault) -> Fault {
    if e == net::OFFLINE { OFFLINE } else { e }
}

/// An access token that still works, renewed first when it's about to expire or was `refused`.
fn token(refused: Option<&str>, cancel: &AtomicBool) -> Check<String> {
    if let Some(t) = current(refused)? {
        return Ok(t);
    }
    let (tx, rx) = mpsc::channel();
    let refused = refused.map(str::to_string);
    // On its own thread: cancelling stops the wait for it, never the renewal.
    thread::spawn(move || tx.send(renew(refused.as_deref())));
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(r) => return r,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(UNFINISHED),
            Err(mpsc::RecvTimeoutError::Timeout) if cancel.load(Ordering::Acquire) => {
                return Err(CANCELLED);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}
fn current(refused: Option<&str>) -> Check<Option<String>> {
    let n = now_in();
    if n.saved.is_none() {
        return Err(SIGNED_OUT);
    }
    let good = |(t, until): &&Access| *until > now() + EARLY && Some(t.as_str()) != refused;
    Ok(n.access.as_ref().filter(good).map(|(t, _)| t.clone()))
}
fn renew(refused: Option<&str>) -> Check<String> {
    let _one = RENEWING.lock().unwrap_or_else(PoisonError::into_inner);
    // Another action may have renewed it while this one waited.
    if let Some(t) = current(refused)? {
        return Ok(t);
    }
    let (old, turn) = {
        let n = now_in();
        (n.saved.clone().ok_or(AGAIN)?, n.turn)
    };
    let body = form(&[
        ("grant_type", "refresh_token"),
        ("client_id", &old.client),
        ("refresh_token", &old.refresh),
        ("resource", API),
    ]);
    let r = net::post_form(TOKEN, &body, 30, 64 << 10, &NEVER).map_err(offline)?;
    let reply: Value = serde_json::from_slice(&r.body).unwrap_or_default();
    let renewed = match r.status {
        200 => tokens(&reply).ok_or(UNFINISHED),
        s => Err(refusal(s, &reply)),
    };
    let mut n = now_in();
    if n.turn != turn {
        // Removed, or signed in afresh, meanwhile: nothing of this one is kept.
        drop(n);
        if let Ok((_, refresh)) = renewed {
            revoke(&Saved { refresh, ..old })
        }
        return Err(CANCELLED);
    }
    match renewed {
        Ok((access, refresh)) => {
            let new = Saved { refresh, ..old };
            // Should the safe refuse, the sign-in still holds until WheelAI quits.
            let _ = store(&new);
            n.saved = Some(new);
            n.access = Some(access.clone());
            Ok(access.0)
        }
        Err(e) => {
            // It's over for good, so it goes.
            if e == AGAIN {
                let _ = keys::forget(ID);
                (n.saved, n.access) = (None, None);
            }
            Err(e)
        }
    }
}
/// Why a renewal was turned down. Only a renewal token that's spent for good ends the sign-in.
fn refusal(status: u16, reply: &Value) -> Fault {
    match code(reply) {
        "invalid_grant"
        | "invalid_refresh_token"
        | "token_expired"
        | "refresh_token_expired"
        | "refresh_token_invalidated"
        | "refresh_token_reused" => AGAIN,
        _ if status == 429 || status >= 500 => BUSY,
        _ => UNFINISHED,
    }
}

/// Why the API turned a request down. What it says is only compared, never shown or logged.
fn fault(status: u16, code: &str) -> Fault {
    match (status, code) {
        (_, "subscription_sharing_usage_limit_exceeded") => LIMIT,
        (_, "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable") => {
            BUSY
        }
        (_, "subscription_sharing_user_not_eligible") => REFUSED,
        (401, _) => AGAIN,
        // Its plan, its workspace or its country isn't allowed.
        (403, _) => REFUSED,
        (429 | 500.., _) => BUSY,
        _ => UNFINISHED,
    }
}
fn send(
    token: &str,
    path: &str,
    body: Option<&Value>,
    (seconds, limit): (u64, usize),
    cancel: &AtomicBool,
) -> Check<net::Response> {
    let bearer = format!("Bearer {token}");
    let headers = [("Authorization", bearer.as_str())];
    net::request(
        &format!("{API}{path}"),
        &headers,
        body,
        seconds,
        limit,
        cancel,
    )
    .map_err(offline)
}
fn judge(r: net::Response) -> Check<Vec<u8>> {
    if r.status == 200 {
        return Ok(r.body);
    }
    let v: Value = serde_json::from_slice(&r.body).unwrap_or_default();
    Err(fault(r.status, code(&v)))
}
/// The models this account may use, cheapest first.
fn models(token: &str, cancel: &AtomicBool) -> Check<Vec<Model>> {
    let r = judge(send(token, "/models", None, (30, 8 << 20), cancel)?)?;
    let list = serde_json::from_slice(&r).unwrap_or_default();
    let models = catalog(&list);
    if models.is_empty() {
        return Err(Why::Broken.say("No ChatGPT models available"));
    }
    Ok(models)
}
fn catalog(list: &Value) -> Vec<Model> {
    let mut models: Vec<Model> = list["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| {
            let id = m["slug"].as_str().filter(|id| model_id(id))?;
            let levels = m["supported_reasoning_levels"].as_array();
            Some(Model {
                id: id.into(),
                name: m["display_name"].as_str().unwrap_or(id).into(),
                detail: m["description"].as_str().unwrap_or_default().into(),
                cost: level(price(id)),
                efforts: levels
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e["effort"].as_str().map(Into::into))
                    .collect(),
            })
        })
        .collect();
    models.sort_by(|a, b| price(&a.id).total_cmp(&price(&b.id)));
    models
}
/// The account's models. OpenAI doesn't say here which plan it is or how much of it is left.
pub fn account(cancel: &AtomicBool) -> Check<Account> {
    let first = token(None, cancel)?;
    let models = match models(&first, cancel) {
        Err(e) if e == AGAIN => models(&token(Some(&first), cancel)?, cancel)?,
        r => r?,
    };
    Ok(Account {
        label: "Signed in".into(),
        models,
        usage: None,
    })
}

fn body(model: &Model, rules: &str, instruction: &str, text: &str) -> Value {
    let task = json!({"instruction": instruction, "text": text}).to_string();
    let mut b = json!({
        "model": model.id,
        "instructions": rules,
        "input": [{"role": "user", "content": [{"type": "input_text", "text": task}]}],
        "text": {"format": {"type": "json_schema", "name": "rewrite", "strict": true,
            "schema": {"type": "object", "properties": {"text": {"type": "string"}},
                "required": ["text"], "additionalProperties": false}}},
        // OpenAI is asked not to store the request. It takes no other kind from a plan.
        "store": false,
        "stream": true
    });
    if let Some(e) = codex::effort(model) {
        b["reasoning"] = json!({"effort": e})
    }
    b
}
/// The answer in a stream of events, which counts only once it's completed.
fn stream(body: &str) -> Check<String> {
    let mut text = String::new();
    for line in body.lines() {
        let Some(event) = line
            .strip_prefix("data:")
            .and_then(|d| serde_json::from_str::<Value>(d.trim()).ok())
        else {
            continue;
        };
        match event["type"].as_str() {
            Some("response.output_text.delta") => {
                text += event["delta"].as_str().unwrap_or_default()
            }
            Some("response.completed") => return Ok(text),
            Some("response.failed") => return Err(fault(200, code(&event["response"]))),
            Some("response.incomplete") => return Err(UNFINISHED),
            Some("error") => return Err(fault(200, code(&event))),
            _ => {}
        }
    }
    Err(UNFINISHED)
}
pub fn rewrite(
    model: &Model,
    rules: &str,
    instruction: &str,
    text: &str,
    cancel: &AtomicBool,
) -> Check<String> {
    let body = body(model, rules, instruction, text);
    let ask = |token: &str| {
        judge(send(
            token,
            "/responses",
            Some(&body),
            (60, 1 << 20),
            cancel,
        )?)
    };
    let first = token(None, cancel)?;
    let raw = match ask(&first) {
        Err(e) if e == AGAIN => ask(&token(Some(&first), cancel)?)?,
        r => r?,
    };
    reply(&stream(&String::from_utf8_lossy(&raw))?)
}

#[cfg(test)]
mod tests;
