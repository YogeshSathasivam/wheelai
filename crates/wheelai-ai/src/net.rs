//! HTTPS through the system's own curl, as the updater does: WheelAI ships no TLS stack and trusts
//! the certificates the system trusts. The whole request, key and text included, reaches curl on
//! stdin as a config file, so nothing secret shows in the process list. Only HTTPS, no
//! redirects, a deadline and a size cap.
use crate::{Check, Fault, Session, UNREACHED, Why, scratch};
use serde_json::Value;
use std::{path::PathBuf, sync::atomic::AtomicBool};

/// Stands for "no answer at all"; each AI turns it into its own message.
pub const OFFLINE: Fault = Why::Unreachable.say("offline");

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

fn curl() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")?;
        Some(PathBuf::from(root).join(r"System32\curl.exe"))
    }
    #[cfg(not(windows))]
    Some(PathBuf::from("/usr/bin/curl"))
}
/// A quoted value for curl's config file.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
/// The config curl reads from stdin. Refuses what could break out of a line or read a file.
fn config(url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Check<String> {
    let mut c = head(url, headers)?;
    if let Some(body) = body {
        // Compact JSON has no raw line breaks, and an object never starts with curl's `@`.
        let json = body.to_string();
        if !json.starts_with('{') {
            return Err(UNREACHED);
        }
        c += "header = \"Content-Type: application/json\"\n";
        c += &format!("data-binary = {}\n", quote(&json));
    }
    Ok(c)
}
/// The address and headers of a request, for curl's config.
fn head(url: &str, headers: &[(&str, &str)]) -> Check<String> {
    let clean = |s: &str| !s.chars().any(char::is_control);
    if !url.starts_with("https://") || !clean(url) {
        return Err(UNREACHED);
    }
    let mut c = format!("url = {}\n", quote(url));
    for (name, value) in headers {
        if !clean(name) || !clean(value) || name.contains(':') {
            return Err(UNREACHED);
        }
        c += &format!("header = {}\n", quote(&format!("{name}: {value}")));
    }
    Ok(c)
}
/// The body and status curl wrote, the status on the last line.
fn split(out: &[u8]) -> Option<Response> {
    let at = out.iter().rposition(|b| *b == b'\n')?;
    let status = std::str::from_utf8(&out[at + 1..])
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Response {
        status,
        body: out[..at].to_vec(),
    })
}
/// Sends a request and returns whatever status came back. Fails with [`OFFLINE`] when there was
/// no answer, or the session's own reason when cancelled or too slow.
pub fn request(
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
    seconds: u64,
    limit: usize,
    cancel: &AtomicBool,
) -> Check<Response> {
    run(config(url, headers, body)?, seconds, limit, cancel)
}
/// Posts a form, as OAuth's token requests want. `form` is already percent-encoded.
pub fn post_form(
    url: &str,
    form: &str,
    seconds: u64,
    limit: usize,
    cancel: &AtomicBool,
) -> Check<Response> {
    if form.starts_with('@') || form.chars().any(char::is_control) {
        return Err(UNREACHED);
    }
    let mut input = head(url, &[])?;
    input += &format!("data-binary = {}\n", quote(form));
    run(input, seconds, limit, cancel)
}
/// Runs curl with a config on its stdin.
fn run(input: String, seconds: u64, limit: usize, cancel: &AtomicBool) -> Check<Response> {
    let curl = curl().ok_or(UNREACHED)?;
    let dir = scratch()?;
    let max = seconds.saturating_sub(2).max(5).to_string();
    let mut session = Session::new(&curl, seconds, cancel)?;
    // A company proxy still applies; nothing else from the environment reaches curl.
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        if let Some(v) = std::env::var_os(key) {
            session = session.env(key, v)
        }
    }
    let args = [
        "-q",
        "--config",
        "-",
        "--silent",
        "--proto",
        "=https",
        "--max-redirs",
        "0",
        "--connect-timeout",
        "10",
        "--max-time",
        &max,
        "--user-agent",
        concat!("WheelAI/", env!("CARGO_PKG_VERSION")),
        "--write-out",
        "\n%{http_code}",
    ];
    let (ok, out) = session.invoke_up_to(dir.path(), &args, &input, limit)?;
    if !ok {
        return Err(OFFLINE);
    }
    split(&out).filter(|r| r.status != 0).ok_or(OFFLINE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn config_is_one_safe_line_each() {
        let c = config(
            "https://example.com/v1",
            &[("Authorization", "Bearer k\"ey\\")],
            Some(&json!({"text": "a \"quote\"\nnext @line"})),
        )
        .unwrap();
        assert_eq!(c.lines().count(), 4);
        assert!(c.contains(r#"header = "Authorization: Bearer k\"ey\\""#));
        assert!(c.contains(r#"data-binary = "{\"text\":\"a \\\"quote\\\"\\nnext @line\"}""#));
        for (url, header) in [
            ("http://example.com", ("A", "b")),
            ("https://example.com\nurl = x", ("A", "b")),
            ("https://example.com", ("A", "b\nurl = x")),
            ("https://example.com", ("A: b", "c")),
        ] {
            assert!(config(url, &[header], None).is_err(), "{url} {header:?}");
        }
    }
    #[test]
    fn status_from_the_last_line() {
        let r = split(b"{\"a\":1}\n\n429").unwrap();
        assert_eq!((r.status, r.body.as_slice()), (429, &b"{\"a\":1}\n"[..]));
        assert!(split(b"no status").is_none());
    }
}
