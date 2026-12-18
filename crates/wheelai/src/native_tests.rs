//! App flow tests. The ignored one edits a real document and needs a foreground TextEdit window.
use super::*;

#[test]
#[ignore = "Rewrites the selected text in the frontmost TextEdit document, then undoes it"]
fn textedit_round_trip() {
    let tx = Transaction::begin(wheelai_platform::capture(&[]).unwrap()).unwrap();
    let original = tx.text().to_string();
    let start = Instant::now();
    let model = ai::Model {
        id: "gpt-6-luna".into(),
        name: String::new(),
        detail: String::new(),
        cost: 0,
        efforts: vec![],
    };
    let answer = ai::rewrite(
        ai::Kind::Copilot,
        &model,
        "Improve clarity and natural wording.",
        &original,
        false,
        &AtomicBool::new(false),
    )
    .unwrap();
    let inference = start.elapsed();
    let undo = tx.apply(&answer, 8).unwrap();
    undo.restore().unwrap();
    eprintln!(
        "Rewrite {inference:?}, apply and undo {:?}",
        start.elapsed() - inference
    );
}

fn local(s: &mut State, text: &str, from: usize, to: usize) {
    s.scratch = TextEdit::new(text);
    s.scratch.focused = true;
    s.scratch.set_selection(from, to);
}
#[test]
fn nothing_selected_starts_nothing() {
    let mut s = State::new();
    s.run("rephrase", "");
    assert!(s.job.is_none());
}
#[test]
fn pause_supersedes_an_inflight_request() {
    let mut s = State::new();
    let token = Arc::new(AtomicBool::new(false));
    s.job = Some(token.clone());
    s.toggle_pause();
    assert!(s.paused && token.load(std::sync::atomic::Ordering::Acquire));
    assert!(s.job.is_none());
}
#[test]
fn local_rewrite_replaces_only_the_selection_and_undoes() {
    let mut s = State::new();
    local(&mut s, "keep this. fix me. keep that.", 11, 18);
    let (start, end) = s.scratch.range();
    assert_eq!(&s.scratch.text[start..end], "fix me.");
    s.local = Some(workflow::Local::new(start, "fix me."));
    s.finish_for_test("Fixed it.");
    assert_eq!(s.scratch.text, "keep this. Fixed it. keep that.");
    s.restore();
    assert_eq!(s.scratch.text, "keep this. fix me. keep that.");
}
#[test]
fn newer_edits_survive_undo() {
    let mut s = State::new();
    local(&mut s, "one two", 4, 7);
    s.local = Some(workflow::Local::new(4, "two"));
    s.finish_for_test("2!");
    assert_eq!(s.scratch.text, "one 2!");
    s.scratch = TextEdit::new("rewritten by hand");
    s.restore();
    assert_eq!(s.scratch.text, "rewritten by hand");
}
