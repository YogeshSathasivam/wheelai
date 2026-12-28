//! What the browser sign-ins share: random values, encodings, and a page on this computer for the
//! browser to come back to.
use crate::{CANCELLED, Check, Why};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

const FAILED: crate::Fault = Why::Unfinished.say("Sign-in didn't finish. Try again.");
/// How long the browser has to come back.
const PATIENCE: Duration = Duration::from_secs(300);

/// Unpadded base64url, as PKCE wants it.
pub fn base64url(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 3);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char)
        }
    }
    out
}
pub fn random(n: usize) -> Check<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|_| FAILED)?;
    Ok(base64url(&b))
}
/// Percent-encodes everything but unreserved characters.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A port on this computer, reachable from nowhere else.
pub struct Loopback {
    listeners: Vec<TcpListener>,
    pub port: u16,
}
impl Loopback {
    pub fn open() -> Check<Self> {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| FAILED)?;
        let port = v4.local_addr().map_err(|_| FAILED)?.port();
        // `localhost` may resolve to either address, so listen on both when IPv6 is there.
        let listeners = [
            Some(v4),
            TcpListener::bind((Ipv6Addr::LOCALHOST, port)).ok(),
        ]
        .into_iter()
        .flatten()
        .filter(|l| l.set_nonblocking(true).is_ok())
        .collect();
        Ok(Self { listeners, port })
    }
    /// Waits for the browser's request. `read` is given each request's first line, and says what
    /// it holds and what the page tells the person when it's the one waited for; any other gets a
    /// 404. Nothing when five minutes go by without it.
    pub fn wait<T>(
        self,
        read: impl Fn(&str) -> Option<(T, &'static str)>,
        cancel: &AtomicBool,
    ) -> Check<Option<T>> {
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if cancel.load(Ordering::Acquire) {
                return Err(CANCELLED);
            }
            for l in &self.listeners {
                if let Ok((s, _)) = l.accept()
                    && let Some(found) = serve(s, &read)
                {
                    return Ok(Some(found));
                }
            }
            thread::sleep(Duration::from_millis(50))
        }
        Ok(None)
    }
}
/// Answers one browser request.
fn serve<T>(mut s: TcpStream, read: impl Fn(&str) -> Option<(T, &'static str)>) -> Option<T> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut buf = [0u8; 8192];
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
    let (found, status, words) = match read(request.lines().next().unwrap_or("")) {
        Some((found, words)) => (Some(found), "200 OK", words),
        None => (None, "404 Not Found", "Nothing here."),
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

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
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
        assert_eq!(
            encode("http://localhost:80/a"),
            "http%3A%2F%2Flocalhost%3A80%2Fa"
        );
    }
    #[test]
    fn waits_past_other_requests_for_its_own() {
        let l = Loopback::open().unwrap();
        let port = l.port;
        let ask = move |line: &str| {
            let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            write!(s, "{line}\r\nHost: x\r\n\r\n").unwrap();
            let mut got = String::new();
            s.read_to_string(&mut got).unwrap();
            got
        };
        let browser = thread::spawn(move || {
            assert!(ask("GET /favicon.ico HTTP/1.1").starts_with("HTTP/1.1 404"));
            assert!(ask("GET /mine HTTP/1.1").contains("Welcome back"));
        });
        let read = |line: &str| line.contains("/mine").then_some((7, "Welcome back"));
        assert_eq!(l.wait(read, &AtomicBool::new(false)), Ok(Some(7)));
        browser.join().unwrap();
        let l = Loopback::open().unwrap();
        assert_eq!(l.wait(read, &AtomicBool::new(true)), Err(CANCELLED));
    }
}
