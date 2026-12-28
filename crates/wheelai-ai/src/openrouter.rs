//! Signing in with OpenRouter: its official OAuth PKCE flow for desktop apps. The browser comes
//! back to a one-time listener on this computer, and the key it hands over goes straight to the
//! system's key safe.
use crate::{CANCELLED, Check, Fault, Kind, Why, keys, net};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

/// The spending limit the sign-in page suggests for WheelAI's key, in dollars: the least it takes.
/// Free models don't use any of it, so a cent is all that could ever be spent.
const LIMIT: &str = "0.01";
const FAILED: Fault = Why::Unfinished.say("OpenRouter sign-in didn't finish. Try again.");

/// Unpadded base64url, as PKCE wants it.
fn base64url(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 3);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ABC[((n >> (18 - 6 * i)) & 63) as usize] as char)
        }
    }
    out
}
fn random(n: usize) -> Check<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|_| FAILED)?;
    Ok(base64url(&b))
}
/// Percent-encodes everything but unreserved characters.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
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
/// Answers one browser request, returning the code when it's the one we're waiting for.
fn serve(mut s: TcpStream, path: &str) -> Option<String> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut buf = [0u8; 4096];
    let mut n = 0;
    while n < buf.len() {
        match s.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let request = String::from_utf8_lossy(&buf[..n]);
    let found = code(request.lines().next().unwrap_or(""), path);
    let (status, words) = match found {
        Some(_) => (
            "200 OK",
            "Signed in. You can close this tab and go back to WheelAI.",
        ),
        None => ("404 Not Found", "Nothing here."),
    };
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>WheelAI</title><p style=\"font:16px system-ui;margin:3em\">{words}</p>"
    );
    let _ = write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{page}",
        page.len()
    );
    found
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
    let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| FAILED)?;
    let port = v4.local_addr().map_err(|_| FAILED)?.port();
    // `localhost` may resolve to either address, so listen on both when IPv6 is there.
    let listeners: Vec<TcpListener> = [
        Some(v4),
        TcpListener::bind((Ipv6Addr::LOCALHOST, port)).ok(),
    ]
    .into_iter()
    .flatten()
    .filter(|l| l.set_nonblocking(true).is_ok())
    .collect();
    let callback = format!("http://localhost:{port}/{path}");
    open(format!(
        "https://openrouter.ai/auth?callback_url={}&code_challenge={challenge}&code_challenge_method=S256&key_label=WheelAI&limit={LIMIT}",
        encode(&callback)
    ));
    let deadline = Instant::now() + Duration::from_secs(300);
    let code = 'wait: loop {
        if cancel.load(Ordering::Acquire) {
            return Err(CANCELLED);
        }
        if Instant::now() >= deadline {
            return Err(FAILED);
        }
        for l in &listeners {
            if let Ok((s, _)) = l.accept()
                && let Some(code) = serve(s, &path)
            {
                break 'wait code;
            }
        }
        thread::sleep(Duration::from_millis(50))
    };
    drop(listeners);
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
    fn pkce_challenge() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            base64url(&Sha256::digest(verifier.as_bytes())),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(random(32).unwrap().len(), 43);
    }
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
        assert_eq!(
            encode("http://localhost:80/a"),
            "http%3A%2F%2Flocalhost%3A80%2Fa"
        );
    }
}
