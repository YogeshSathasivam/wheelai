//! What happens to an AI's answer: which AI's is used, and whether it still goes in.
use super::*;
use crate::native_tests::scratch_state;
use ai::Kind::{Codex, Groq, Mistral};

/// Asks Codex, Groq and Mistral in turn, each saying what `says` has for it. Returns how it went
/// and who was asked.
fn asked(says: [Result<&str, ai::Fault>; 3]) -> (Asked, Vec<ai::Kind>) {
    let route = [(Codex, 0), (Groq, 1), (Mistral, 2)];
    let tried = std::cell::RefCell::new(vec![]);
    let asked = ask_each(&route, |kind, i| {
        tried.borrow_mut().push(kind);
        says[*i].map(Edit::from)
    });
    (asked, tried.into_inner())
}
#[test]
fn a_busy_ai_hands_over_and_a_refused_answer_is_final() {
    let busy = Err(ai::Why::Busy.say("Codex is busy"));
    let (a, tried) = asked([busy, Ok("Hi"), Ok("Hello")]);
    assert_eq!(tried, [Codex, Groq]);
    assert_eq!(a.answer.unwrap().1, Groq);
    assert_eq!(a.errors.len(), 1);
    // Both count for the Insights page, with how each went.
    let how: Vec<_> = a.tries.iter().map(|t| (t.0, t.1)).collect();
    assert_eq!(how, [(Codex, Err(ai::Why::Busy)), (Groq, Ok(()))]);
    // An answer that was refused, or an action that was cancelled, asks nobody else.
    for last in [
        "Important details changed. Original kept.".into(),
        ai::CANCELLED,
    ] {
        let (a, tried) = asked([Err(last), Ok("Hi"), Ok("Hello")]);
        assert_eq!(tried, [Codex]);
        assert!(a.answer.is_none());
    }
    // When none can answer, all were asked.
    let (a, tried) = asked([busy, busy, busy]);
    assert_eq!((tried.len(), a.errors.len()), (3, 3));
    assert!(a.answer.is_none());
}
/// A state rewriting the whole Try it field, "one", and its token.
fn rewriting() -> (State, tempfile::TempDir, Arc<AtomicBool>) {
    let (mut s, dir) = scratch_state();
    s.scratch = TextEdit::new("one");
    s.local = Some(Local::new(0, "one"));
    let token = Arc::new(AtomicBool::new(false));
    s.job = Some(token.clone());
    (s, dir, token)
}
#[test]
fn a_backups_answer_goes_in_and_the_busy_ai_rests() {
    let (mut s, _dir, token) = rewriting();
    let (a, _) = asked([Err(ai::Why::Busy.say("Codex is busy")), Ok("two"), Ok("")]);
    s.answered(a, false, &token);
    assert_eq!(s.scratch.text, "two");
    assert!(s.job.is_none() && s.resting[Codex.index()].is_some());
    assert!(s.resting[Groq.index()].is_none());
}
#[test]
fn an_answer_after_cancelling_changes_nothing() {
    let (mut s, _dir, token) = rewriting();
    s.cancel();
    assert!(token.load(Ordering::Acquire), "the AI wasn't told to stop");
    let (a, _) = asked([Ok("two"), Ok(""), Ok("")]);
    s.answered(a, false, &token);
    assert_eq!(s.scratch.text, "one");
    // Nor may it stand in for the action started since.
    let (mut s, _dir, old) = rewriting();
    let newer = Arc::new(AtomicBool::new(false));
    s.job = Some(newer.clone());
    let (a, _) = asked([Ok("two"), Ok(""), Ok("")]);
    s.answered(a, false, &old);
    assert_eq!(s.scratch.text, "one");
    assert!(s.running(&newer));
}
#[test]
fn a_failure_leaves_the_text_alone_and_ends_the_action() {
    let (mut s, _dir, token) = rewriting();
    let late = Err(ai::Why::Late.say("The AI took too long. Try again."));
    let (a, _) = asked([late; 3]);
    s.answered(a, false, &token);
    assert_eq!(s.scratch.text, "one");
    assert!(s.job.is_none() && s.local.is_none());
    assert!(s.stage != Stage::Busy && s.stage != Stage::Done);
}
