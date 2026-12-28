//! Signing in with OpenRouter: its official OAuth PKCE flow for desktop apps. The browser comes
//! back to a one-time listener on this computer, and the key it hands over goes straight to the
//! system's key safe.
use crate::loopback::{Loopback, base64url, encode, random};
use crate::{CANCELLED, Check, Fault, Kind, Why, keys, net};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};

/// The spending limit the sign-in page suggests for WheelAI's key, in dollars: the least it takes.
/// Free models don't use any of it, so a cent is all that could ever be spent.
const LIMIT: &str = "0.01";
const FAILED: Fault = Why::Unfinished.say("OpenRouter sign-in didn't finish. Try again.");

/// The code from the browser's request for `/{path}?code=…`, if that's what it is.
fn code(request: &str, path: &str) -> Option<String> {
    let target = request.strip_prefix("GET /")?.split(' ').next()?;
    let (p, query) = target.split_once('?')?;
    if p != path {
        return None;
    }
    query
        .split('&')
        .find_map(|kv| kv.strip_prefix("code="))
        .filter(|c| {
            (1..=512).contains(&c.len())
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
        })
        .map(str::to_string)
}
/// Signs in and saves the key to the key safe.
pub fn sign_in(open: &dyn Fn(String), cancel: &AtomicBool) -> Check<()> {
    let key = key(open, cancel)?;
    // Cancelled as the browser came back: nothing is kept.
    if cancel.load(Ordering::Acquire) {
        return Err(CANCELLED);
    }
    keys::save(Kind::OpenRouter.id(), &key)?;
    crate::api::free::allow();
    Ok(())
}
/// Opens OpenRouter's sign-in with `open` and waits up to five minutes for the browser to come
/// back with a key.
pub(crate) fn key(open: &dyn Fn(String), cancel: &AtomicBool) -> Check<String> {
    let verifier = random(32)?;
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    // An unguessable path stands in for OAuth's `state`: other requests get a 404.
    let path = random(16)?;
    let back = Loopback::open()?;
    let callback = format!("http://localhost:{}/{path}", back.port);
    open(format!(
        "https://openrouter.ai/auth?callback_url={}&code_challenge={challenge}&code_challenge_method=S256&key_label=WheelAI&limit={LIMIT}",
        encode(&callback)
    ));
    let read = |line: &str| {
        let words = "Signed in. You can close this tab and go back to WheelAI.";
        code(line, &path).map(|c| (c, words))
    };
    let code = back.wait(read, cancel)?.ok_or(FAILED)?;
    let body = json!({"code": code, "code_verifier": verifier, "code_challenge_method": "S256"});
    let r = match net::request(
        "https://openrouter.ai/api/v1/auth/keys",
        &[],
        Some(&body),
        30,
        64 << 10,
        cancel,
    ) {
        Err(e) if e == net::OFFLINE => {
            return Err(Why::Unreachable.say("OpenRouter is unreachable. Check your connection."));
        }
        r => r?,
    };
    (r.status == 200)
        .then(|| serde_json::from_slice::<Value>(&r.body).ok())
        .flatten()
        .and_then(|v| v["key"].as_str().map(str::to_string))
        .ok_or(FAILED)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_our_callback_counts() {
        assert_eq!(
            code("GET /abc?code=x-1_2.3 HTTP/1.1", "abc").as_deref(),
            Some("x-1_2.3")
        );
        for line in [
            "GET /other?code=x HTTP/1.1",
            "GET /abc HTTP/1.1",
            "GET /abc?code=<script> HTTP/1.1",
            "GET /abc?code= HTTP/1.1",
            "POST /abc?code=x HTTP/1.1",
        ] {
            assert_eq!(code(line, "abc"), None, "{line}");
        }
    }
}
