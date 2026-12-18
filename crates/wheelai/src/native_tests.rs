//! Ignored interactive tests. Use a dedicated unsent sample in the foreground.
use super::*;

#[test]
#[ignore = "Sends only the fixed sample, replaces the selected fixture and immediately undoes it"]
fn fixture_round_trip() {
    let prefs = Preferences::default();
    let tx = Transaction::begin(wheelai_platform::capture(&prefs.excluded).unwrap()).unwrap();
    assert!(
        tx.text() == ai::SAMPLE,
        "Select only the exact synthetic fixture"
    );
    let start = Instant::now();
    let answer = ai::practice("rephrase", "", &AtomicBool::new(false)).unwrap();
    let inference = start.elapsed();
    let undo = tx.apply(&answer, 8).unwrap();
    let apply = start.elapsed() - inference;
    undo.restore().unwrap();
    eprintln!(
        "Probe {inference:?}, verified application {apply:?}, Undo {:?}",
        start.elapsed() - inference - apply
    );
}

#[test]
fn invalid_draft_does_not_start_a_request() {
    let mut s = State::new();
    s.practice = TextEdit::new("unsent sample other than the fixture");
    s.demo = true;
    s.run("rephrase", "");
    assert!(s.job.is_none());
    assert!(s.status.contains("Reset"));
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
fn newer_practice_edits_survive_undo() {
    let mut s = State::new();
    s.practice = TextEdit::new("newer writing");
    s.undo_demo = Some(("old result".into(), Instant::now() + Duration::from_secs(5)));
    s.restore();
    assert_eq!(s.practice.text, "newer writing");
}
