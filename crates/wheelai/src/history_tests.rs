//! What History keeps as actions end, and what turning it off, Undo and failures do to it.
use super::*;
use crate::native_tests::scratch_state;
use wheelai_core::HISTORY_MAX;

/// A state whose settings and history go to a throwaway folder.
fn state() -> (State, tempfile::TempDir) {
    let (mut s, dir) = scratch_state();
    s.history = Past::open(Some(dir.path().join("history.json")), Some(&s.settings));
    s.doing = ("rephrase".into(), String::new());
    (s, dir)
}
fn keep(s: &mut State, text: &str, placed: bool) {
    let app = Source::new("com.tinyspeck.slackmacgap", "Slack");
    s.keep_result(&text.into(), Some(&app), placed)
}
fn texts(s: &State) -> Vec<&str> {
    let items = s.history.kept.items();
    items.iter().map(|i| i.text.as_str()).collect()
}
fn on_disk(dir: &tempfile::TempDir) -> Option<String> {
    std::fs::read_to_string(dir.path().join("history.json")).ok()
}

#[test]
fn results_are_saved_and_read_at_the_next_launch() {
    let (mut s, dir) = state();
    keep(&mut s, "Placed", true);
    keep(&mut s, "Offered", false);
    assert!(on_disk(&dir).is_none(), "saved while the bubble moves");
    s.save_history();
    assert!(on_disk(&dir).unwrap().contains("Offered"));
    let next = Past::open(Some(dir.path().join("history.json")), Some(&s.settings));
    assert!(next.kept == s.history.kept);
    let i = &next.kept.items()[1];
    assert_eq!(
        (i.name.as_str(), i.app_name.as_str()),
        ("Rephrase", "Slack")
    );
}
#[test]
fn nothing_is_kept_while_off_or_when_settings_cannot_be_read() {
    let (mut s, dir) = state();
    s.switch_history();
    assert!(!s.settings.keep_history && s.history.ask.is_none());
    keep(&mut s, "Off", true);
    s.save_history();
    assert!(s.history.kept.items().is_empty() && on_disk(&dir).is_none());
    // A file left behind goes at the next launch.
    let path = dir.path().join("history.json");
    std::fs::write(&path, "left behind").unwrap();
    Past::open(Some(path), Some(&s.settings));
    assert!(on_disk(&dir).is_none());
    // Without its settings WheelAI runs on defaults, which say on.
    let (mut s, dir) = state();
    s.location = None;
    keep(&mut s, "Unknown", true);
    s.save_history();
    assert!(on_disk(&dir).is_none());
}
#[test]
fn turning_off_warns_then_deletes_everything() {
    let (mut s, dir) = state();
    keep(&mut s, "Dear Priya", true);
    s.save_history();
    s.switch_history();
    assert_eq!(s.history.ask, Some(Ask::TurnOff));
    // Cancel changes nothing.
    s.dismiss();
    assert!(s.settings.keep_history);
    assert_eq!(texts(&s), ["Dear Priya"]);
    s.switch_history();
    s.answer(Ask::TurnOff);
    assert!(!s.settings.keep_history && s.history.ask.is_none());
    assert!(s.history.kept.items().is_empty() && on_disk(&dir).is_none());
    let saved = Preferences::load(&dir.path().join("preferences.json")).unwrap();
    assert!(!saved.keep_history);
    // Back on, it starts empty.
    s.switch_history();
    assert!(s.settings.keep_history && s.history.kept.items().is_empty());
}
#[test]
fn a_history_that_cannot_be_deleted_stays_on_and_says_so() {
    let (mut s, dir) = state();
    keep(&mut s, "Still here", true);
    // A folder in the file's place can't be deleted as a file.
    std::fs::create_dir(dir.path().join("history.json")).unwrap();
    s.switch_history();
    s.answer(Ask::TurnOff);
    assert!(s.settings.keep_history);
    assert_eq!(s.history.ask, Some(Ask::TurnOff));
    assert_eq!(s.history.error, Some(NOT_DELETED));
    assert_eq!(texts(&s), ["Still here"]);
    // Nor can it be saved: the page says so and it's tried again later.
    s.save_history();
    assert!(s.history.failed && s.history.due.is_some());
}
#[test]
fn fewer_days_warns_only_when_it_deletes_something() {
    let (mut s, _dir) = state();
    keep(&mut s, "New", true);
    s.choose_days(7);
    assert_eq!((s.settings.history_days, s.history.ask), (7, None));
    let edit = "Two days old".into();
    s.history.kept.add(&Written {
        at: now() - 2 * 86_400_000,
        action: "rephrase",
        name: "Rephrase",
        app: None,
        edit: &edit,
        placed: true,
    });
    s.choose_days(1);
    assert_eq!((s.settings.history_days, texts(&s).len()), (7, 2));
    s.answer(Ask::Days(1));
    assert_eq!(s.settings.history_days, 1);
    assert_eq!(texts(&s), ["New"]);
}
#[test]
fn undo_takes_back_only_its_own_result() {
    let (mut s, dir) = state();
    keep(&mut s, "First", true);
    keep(&mut s, "Undone", true);
    keep(&mut s, "Offered", false);
    let last = s.last_kept().unwrap();
    s.forget_result(last);
    assert_eq!(texts(&s), ["Offered", "First"]);
    assert!(!on_disk(&dir).unwrap().contains("Undone"));
    assert!(s.last_kept().is_none());
}
#[test]
fn practice_text_is_never_kept() {
    let (mut s, _dir) = state();
    s.scratch = TextEdit::new("fix me");
    s.scratch.set_selection(0, 6);
    s.local = Some(workflow::Local::new(0, "fix me"));
    s.finish_for_test("Fixed it.");
    assert_eq!(s.scratch.text, "Fixed it.");
    assert!(s.history.kept.items().is_empty());
}
#[test]
fn an_app_kept_out_takes_its_results_along() {
    let (mut s, dir) = state();
    keep(&mut s, "From Slack", true);
    s.keep_result(&"From nowhere".into(), None, true);
    assert_eq!(s.forget_app("COM.tinyspeck.slackmacgap"), 1);
    assert_eq!(texts(&s), ["From nowhere"]);
    assert!(!on_disk(&dir).unwrap().contains("Slack"));
    // With Count which apps off, History doesn't name them either.
    s.settings.count_apps = false;
    keep(&mut s, "No name", true);
    assert!(s.history.kept.items()[0].app_name.is_empty());
}
#[test]
fn a_damaged_file_is_left_alone_until_starting_over() {
    let (mut s, dir) = state();
    let path = dir.path().join("history.json");
    std::fs::write(&path, "nonsense").unwrap();
    s.history = Past::open(Some(path), Some(&s.settings));
    keep(&mut s, "Lost", true);
    s.save_history();
    s.tend_history();
    assert_eq!(on_disk(&dir).unwrap(), "nonsense");
    // Turning it off warns too, as there's a file to lose.
    s.switch_history();
    assert_eq!(s.history.ask, Some(Ask::TurnOff));
    s.answer(Ask::Clear);
    assert!(on_disk(&dir).is_none() && s.keeping());
}
#[test]
fn the_window_never_opens_on_history_by_itself() {
    let (mut s, _dir) = state();
    s.go(Tab::History);
    assert!(!s.settings.history_note, "Home would say it again");
    s.ask(Ask::Clear);
    s.leave_history();
    assert!(s.tab == Tab::Home && s.history.ask.is_none());
}
/// With the warning open, Escape cancels, Return never deletes, and a full page still rests.
#[test]
fn keys_never_delete_and_a_full_page_comes_to_rest() {
    use rune::{Key, KeyEvent};
    for key in [Key::Enter, Key::Escape] {
        let (mut s, _dir) = state();
        for i in 0..HISTORY_MAX {
            keep(&mut s, &format!("Result {i}"), i % 2 == 0)
        }
        s.tab = Tab::History;
        let mut r = rune::Runtime::new(s, views::view, (1200., 860.), rune::Env::new(true, 1.));
        r.frame(0.);
        r.window_focus(true);
        r.update(|s, _| s.switch_history());
        for _ in 0..60 {
            r.frame(1. / 60.);
        }
        let enter = key == Key::Enter;
        r.key(KeyEvent::from(key));
        for _ in 0..240 {
            r.frame(1. / 60.);
        }
        assert!(!r.animating());
        r.update(move |s, _| {
            // On a Mac, Return leaves a focused Cancel alone.
            assert!(s.history.ask.is_none() || enter, "Escape didn't cancel");
            assert!(s.settings.keep_history);
            assert_eq!(s.history.kept.items().len(), HISTORY_MAX);
        });
    }
}
