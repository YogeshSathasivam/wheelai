//! Anthropic's `ant` app, for the Anthropic sign-in. WheelAI asks it for the signed-in account's
//! short-lived token, as Anthropic documents for other HTTP clients, and sends the request itself
//! (see `api`). It never reads `ant`'s files, never passes it the user's environment and never
//! signs out, since the sign-in is shared with Anthropic's other tools.
//!
//! The token stays in memory: never saved, shown or logged. `ant` renews it when it's close to
//! expiring, so a token is reused for ten minutes at most, and once more after a refusal only if
//! `ant` hands back a different one.
use crate::{Check, Fault, Session, Why, app, scratch};
use std::{
    path::PathBuf,
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

/// The message that hands the action on and offers the sign-in.
pub const SIGNED_OUT: Fault = Why::SignedOut.say("Sign in to Anthropic");
const KEEP: Duration = Duration::from_secs(600);

static TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Anthropic's `ant`, where its installer and Homebrew put it. Its install script requires the same
/// Developer ID team.
#[cfg(target_os = "macos")]
const APP: app::App = app::App {
    places: &[
        "~/.local/bin/ant",
        "/opt/homebrew/bin/ant",
        "/usr/local/bin/ant",
    ],
    maker: app::Maker {
        team: "Q6L2SF6YDW",
        identifier: None,
        publisher: "",
    },
    missing: Why::Missing.say("Install the ant app"),
    unsigned: Why::Unsigned.say("ant signature verification failed"),
};
/// Anthropic's signed `ant`. Another program named `ant`, such as Apache Ant or a `go install`
/// build, is passed over.
fn binary() -> Check<PathBuf> {
    #[cfg(target_os = "macos")]
    return APP.find_genuine();
    #[cfg(not(target_os = "macos"))]
    Err(Why::Broken.say("The Anthropic sign-in isn't available here yet"))
}

/// The token from `ant`'s output: one line of printable characters, nothing else.
fn parse(out: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(out).ok()?;
    let token = text.strip_suffix('\n').unwrap_or(text);
    let token = token.strip_suffix('\r').unwrap_or(token);
    ((16..=4096).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_graphic()))
        .then(|| token.to_string())
}
/// Asks `ant` for the signed-in account's token, renewed if it's about to expire.
fn fetch(cancel: &AtomicBool) -> Check<String> {
    let exe = binary()?;
    let dir = scratch()?;
    let args = ["auth", "print-credentials", "--access-token"];
    let (ok, out) = Session::new(&exe, 20, cancel)?.invoke_up_to(dir.path(), &args, "", 4096)?;
    if !ok {
        return Err(SIGNED_OUT);
    }
    parse(&out).ok_or(SIGNED_OUT)
}
/// The signed-in account's token, from memory when it's recent.
pub fn token(cancel: &AtomicBool) -> Check<String> {
    if let Ok(t) = TOKEN.lock()
        && let Some((token, at)) = t.as_ref()
        && at.elapsed() < KEEP
    {
        return Ok(token.clone());
    }
    let token = fetch(cancel)?;
    if let Ok(mut t) = TOKEN.lock() {
        *t = Some((token.clone(), Instant::now()))
    }
    Ok(token)
}
/// A token to replace `refused`, or `None` when `ant` still has only that one.
pub fn renew(refused: &str, cancel: &AtomicBool) -> Check<Option<String>> {
    forget();
    let token = token(cancel)?;
    Ok((token != refused).then_some(token))
}
/// Drops the token kept in memory.
fn forget() {
    if let Ok(mut t) = TOKEN.lock() {
        *t = None
    }
}
/// Runs `ant auth login`: the browser opens to Anthropic's sign-in and `ant` waits for it. With
/// no way to type a code here, `ant` finishes through the browser alone.
pub fn sign_in(cancel: &AtomicBool) -> Check<()> {
    let exe = binary()?;
    let done = app::sign_in(
        Session::new(&exe, 330, cancel)?,
        &["auth", "login"],
        "Finish signing in in Terminal with ant auth login".into(),
    );
    forget();
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_line_token_is_taken() {
        let token = "sk-ant-oat01-0123456789abcdef";
        assert_eq!(
            parse(format!("{token}\n").as_bytes()).as_deref(),
            Some(token)
        );
        assert_eq!(
            parse(format!("{token}\r\n").as_bytes()).as_deref(),
            Some(token)
        );
        for bad in [
            "",
            "\n",
            "short\n",
            "sk-ant-oat01-0123456789abcdef\nsecond-line-here\n",
            "sk-ant-oat01 0123456789abcdef\n",
            "{\n  \"access_token\": \"sk-ant-oat01-0123456789abcdef\"\n}\n",
        ] {
            assert_eq!(parse(bad.as_bytes()), None, "{bad:?}");
        }
        assert_eq!(parse(&[b'a'; 4097]), None);
        assert_eq!(parse(&[0xff; 32]), None);
    }
}
