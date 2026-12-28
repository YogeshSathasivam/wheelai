use super::*;
use std::time::Instant;
#[test]
fn only_this_attempts_callback_counts() {
    let line = "GET /auth/callback?code=a%2Fb&state=s1&client_id=oaiapp_1 HTTP/1.1";
    let found = |client: &str| {
        Some(Back::Code {
            code: "a/b".into(),
            client: client.into(),
        })
    };
    assert_eq!(back(line, "s1", None), found("oaiapp_1"));
    for (line, state) in [
        (line, "s2"),
        ("GET /other?code=a&state=s1&client_id=x HTTP/1.1", "s1"),
        ("POST /auth/callback?code=a&state=s1 HTTP/1.1", "s1"),
        ("GET /auth/callback?code=a HTTP/1.1", "s1"),
        ("GET /auth/callback HTTP/1.1", "s1"),
    ] {
        assert_eq!(back(line, state, Some("x")), None, "{line}");
    }
    let again = "GET /auth/callback?code=a%2Fb&state=s1 HTTP/1.1";
    assert_eq!(back(again, "s1", None), None);
    assert_eq!(back(again, "s1", Some("kept")), found("kept"));
    let no = "GET /auth/callback?error=access_denied&state=s1 HTTP/1.1";
    assert_eq!(back(no, "s1", None), Some(Back::Denied));
}
#[test]
fn a_stream_counts_only_once_completed() {
    let delta = "event: x\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Hi\"}\n\n";
    let end = |t: &str| format!("{delta}{delta}data: {{\"type\":\"{t}\"}}\n");
    assert_eq!(stream(&end("response.completed")), Ok("HiHi".into()));
    assert_eq!(stream(&end("response.incomplete")), Err(UNFINISHED));
    assert_eq!(stream(delta), Err(UNFINISHED));
    let spent = format!(
        "{delta}data: {}\n",
        json!({"type": "response.failed", "response": {"error": {"code": "subscription_sharing_usage_limit_exceeded"}}})
    );
    assert_eq!(stream(&spent), Err(LIMIT));
}
#[test]
fn only_a_spent_renewal_token_ends_the_sign_in() {
    for v in [
        json!({"error": "invalid_grant"}),
        json!({"error": {"code": "refresh_token_reused"}}),
        json!({"code": "refresh_token_expired"}),
    ] {
        assert_eq!(refusal(400, &v), AGAIN);
    }
    assert_eq!(refusal(503, &Value::Null), BUSY);
    assert_eq!(refusal(429, &Value::Null), BUSY);
    // A mistake of WheelAI's, or a company network's own page, isn't a reason to sign out.
    assert_eq!(
        refusal(400, &json!({"error": "invalid_client"})),
        UNFINISHED
    );
    assert_eq!(refusal(407, &Value::Null), UNFINISHED);
}
#[test]
fn refusals_in_words() {
    assert_eq!(
        fault(429, "subscription_sharing_usage_limit_exceeded"),
        LIMIT
    );
    assert_eq!(fault(429, ""), BUSY);
    assert_eq!(fault(503, "subscription_sharing_usage_unavailable"), BUSY);
    assert_eq!(
        fault(403, "subscription_sharing_user_not_eligible"),
        REFUSED
    );
    assert_eq!(fault(403, ""), REFUSED);
    assert_eq!(fault(401, ""), AGAIN);
    assert_eq!(fault(400, "x"), UNFINISHED);
    // The next AI on the list takes over from each that won't pass by trying again.
    assert!(
        [LIMIT, BUSY, REFUSED, AGAIN, OFFLINE]
            .iter()
            .all(|f| f.why.handover())
    );
}
#[test]
fn the_id_token_must_answer_this_sign_in() {
    let t = |claims: Value| {
        let body = base64url(claims.to_string().as_bytes());
        json!({"id_token": format!("h.{body}.s")})
    };
    let good =
        json!({"iss": "https://auth.openai.com", "aud": ["app"], "nonce": "n", "exp": now() + 60});
    assert!(ours(&t(good.clone()), "app", "n"));
    for (key, bad) in [
        ("iss", json!("https://example.com")),
        ("aud", json!("other")),
        ("nonce", json!("old")),
        ("exp", json!(now() - 600)),
    ] {
        let mut c = good.clone();
        c[key] = bad;
        assert!(!ours(&t(c), "app", "n"), "{key}");
    }
    assert!(!ours(&json!({}), "app", "n"));
}
#[test]
fn models_cheapest_first() {
    let list = json!({"models": [
        {"slug": "gpt-6.3-astra", "display_name": "GPT-6.3 Astra", "visibility": "list"},
        {"slug": "gpt-6-luna", "display_name": "GPT-6 Luna", "visibility": "list",
         "supported_reasoning_levels": [{"effort": "minimal"}, {"effort": "high"}]},
        {"slug": "gpt-reserve", "visibility": "hide"},
        {"slug": "Bad Id", "visibility": "list"}
    ]});
    let m = catalog(&list);
    let ids: Vec<_> = m.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["gpt-6-luna", "gpt-6.3-astra"]);
    let b = |m| body(m, RULES, "Fix it", "Hi");
    assert_eq!(b(&m[0])["reasoning"]["effort"], "minimal");
    assert_eq!(b(&m[1])["reasoning"]["effort"], "low");
    assert_eq!(b(&m[0])["store"], false);
}
#[test]
fn encodings_round_trip() {
    for bytes in [&b"f"[..], b"fo", b"foo", b"\xff\x00\x10{\"a\":1}"] {
        assert_eq!(unbase64url(&base64url(bytes)).as_deref(), Some(bytes));
    }
    let url = "https://api.openai.com/v1 a&b";
    assert_eq!(decode(&encode(url)).as_deref(), Some(url));
    assert_eq!(decode("%zz"), None);
    let id = host().unwrap();
    assert!(id.starts_with("urn:uuid:") && id.len() == 45);
    assert_eq!(id.as_bytes()[23], b'4');
}

/// Forgets the access token, as an hour does.
fn expire() {
    now_in().access = None
}
/// Forgets everything but what's in the key safe, as quitting does.
fn relaunch() {
    let mut n = now_in();
    (n.read, n.saved, n.access) = (false, None, None)
}
/// The whole of it with a real account, under a throwaway name in the key safe. Prints no
/// token and nothing about who signed in.
#[test]
#[ignore = "Opens the browser to sign in to ChatGPT, then uses a little of the account's plan"]
fn live_chatgpt() {
    let cancel = &AtomicBool::new(false);
    let open = |url: String| {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .status();
    };
    sign_in(&open, cancel).unwrap();
    let size = keys::load_sign_in(ID).unwrap().len();
    eprintln!("SIGNED IN, {size} bytes saved");
    let account = account(cancel).unwrap();
    let instruction = wheelai_core::Preferences::default()
        .instruction("grammar", "")
        .unwrap();
    let text = "Please dont cancel order #123. The deadline are Friday at 9:30 AM.";
    let run = |m: &Model| rewrite(m, RULES, &instruction, text, cancel);
    // Every model it offers, a few at once.
    let mut failed = vec![];
    for some in account.models.chunks(3) {
        thread::scope(|t| {
            let runs: Vec<_> = some
                .iter()
                .map(|m| {
                    t.spawn(move || {
                        let start = Instant::now();
                        (m, run(m), start.elapsed())
                    })
                })
                .collect();
            for r in runs {
                let (m, got, took) = r.join().unwrap();
                eprintln!("{} {:?} {took:.1?}: {got:?}", m.id, m.efforts);
                failed.extend(got.is_err().then(|| m.id.clone()))
            }
        })
    }
    let model = cheapest(&account.models).unwrap();
    let refresh = || now_in().saved.clone().unwrap().refresh;
    // Expired: three actions at once share one renewal.
    let before = refresh();
    expire();
    thread::scope(|t| {
        let runs: Vec<_> = (0..3).map(|_| t.spawn(|| run(model))).collect();
        assert!(runs.into_iter().all(|r| r.join().unwrap().is_ok()));
    });
    let after = refresh();
    eprintln!("RENEWED, replaced: {}", before != after);
    // Cancelled while renewing: the replacement is still kept, and works after a relaunch.
    expire();
    let stop = AtomicBool::new(false);
    thread::scope(|t| {
        let r = t.spawn(|| token(None, &stop));
        thread::sleep(Duration::from_millis(100));
        stop.store(true, Ordering::Release);
        eprintln!("CANCELLED: {:?}", r.join().unwrap().map(|_| "too late"));
    });
    drop(RENEWING.lock());
    thread::sleep(Duration::from_millis(500));
    drop(RENEWING.lock());
    relaunch();
    assert!(saved());
    assert!(run(model).is_ok());
    eprintln!("RELAUNCHED: works");
    // A refused access token is renewed once.
    now_in().access = Some(("not-a-token".into(), now() + 3600));
    assert!(run(model).is_ok());
    eprintln!("REFUSED TOKEN: renewed");
    // Removed: gone here, and no longer good at OpenAI.
    let gone = now_in().saved.clone().unwrap();
    assert_eq!(forget(), Ok(()));
    assert!(!saved() && keys::load_sign_in(ID).is_none());
    thread::sleep(Duration::from_secs(5));
    now_in().saved = Some(gone);
    assert_eq!(token(None, cancel), Err(AGAIN));
    assert!(!saved());
    eprintln!("REMOVED: OpenAI refuses it");
    assert!(failed.is_empty(), "{failed:?}");
}
