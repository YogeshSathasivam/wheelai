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
#[test]
fn window_never_shrinks_below_its_first_size_unless_the_screen_is_smaller() {
    assert_eq!(min_window(None), WINDOW);
    assert_eq!(min_window(Some((2560., 1400.))), WINDOW);
    // 1080p at 150 %, taskbar left out: the height gives way so the window still fits.
    assert_eq!(min_window(Some((1280., 672.))), (880., 624.));
    assert_eq!(min_window(Some((300., 200.))), (420., 400.));
}

fn ready(model: &str, usage: Option<ai::Usage>) -> providers::Link {
    providers::Link::Ready(ai::Account {
        label: String::new(),
        models: vec![ai::Model {
            id: model.into(),
            name: model.into(),
            detail: String::new(),
            cost: 0,
            efforts: vec![],
        }],
        usage,
    })
}
#[test]
fn tired_ais_wait_while_another_can_run() {
    use ai::Kind::{Codex, OpenRouter};
    let mut s = State::new();
    s.settings.ais = vec![
        wheelai_core::Ai::new(Codex.id()),
        wheelai_core::Ai::new(OpenRouter.id()),
    ];
    s.settings.free_first = false;
    let spent = ai::Usage {
        used: 100,
        resets_at: Some(ai::now() + 3600),
    };
    s.links[Codex.index()] = ready("gpt-6-luna", Some(spent));
    s.links[OpenRouter.index()] = ready("a/b:free", None);
    let kinds = |s: &State| {
        s.route()
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(&s), [OpenRouter]);
    // When every AI is tired, all are tried in the list's order.
    s.rest(OpenRouter, "OpenRouter is busy. Try again soon.");
    assert_eq!(kinds(&s), [Codex, OpenRouter]);
    // A window that has reset is usable again.
    let reset = ai::Usage {
        resets_at: Some(1),
        ..spent
    };
    s.links[Codex.index()] = ready("gpt-6-luna", Some(reset));
    assert_eq!(kinds(&s), [Codex]);
}
#[test]
fn a_reset_reads_in_hours_and_minutes() {
    use crate::ai_page::wait;
    let now = ai::now();
    assert_eq!(wait(now + 12_000), "3 h 20 min");
    assert_eq!(wait(now + 90), "2 min");
    assert_eq!(wait(now.saturating_sub(5)), "1 min");
}
#[test]
fn the_clearest_failure_is_shown() {
    use ai::Kind::{Codex, OpenRouter};
    use providers::last_word;
    let busy = "OpenRouter is busy. Try again soon.";
    let limit = "Codex usage limit reached. Try again later.";
    assert_eq!(last_word(&[(Codex, limit), (OpenRouter, busy)]), busy);
    let sign = "Sign in to OpenRouter";
    assert_eq!(last_word(&[(OpenRouter, sign), (Codex, limit)]), sign);
    let kept = "Important details changed. Original kept.";
    assert_eq!(last_word(&[(OpenRouter, busy), (Codex, kept)]), kept);
}
#[test]
fn a_dragged_ai_lands_where_it_is_dropped() {
    use ai::Kind::{Codex, Copilot, Groq, OpenRouter};
    let list = [Codex, Copilot, OpenRouter, Groq];
    let drop = |kind, from, to| {
        let mut l = list.to_vec();
        providers::Reorder {
            kind,
            from,
            to,
            dy: 0.,
        }
        .apply(&mut l);
        l
    };
    assert_eq!(drop(Codex, 0, 2), [Copilot, OpenRouter, Codex, Groq]);
    assert_eq!(drop(Groq, 3, 0), [Groq, Codex, Copilot, OpenRouter]);
    assert_eq!(drop(Copilot, 1, 9), [Codex, OpenRouter, Groq, Copilot]);
}
/// A state whose preferences go to a throwaway folder, never the real file.
fn scratch_state() -> (State, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = State::new();
    s.settings = Preferences::default();
    s.location = Some(dir.path().join("preferences.json"));
    (s, dir)
}
#[test]
fn a_rewritten_prompt_is_saved_runs_and_restores() {
    let (mut s, dir) = scratch_state();
    s.open_prompt("friendly");
    assert_eq!(s.prompt_text.text, "Make this warm and conversational.");
    s.prompt_text = TextEdit::new("Talk like a pirate.");
    s.save_prompt();
    assert_eq!(s.status, "Saved");
    assert!(s.prompt_for.is_none());
    assert_eq!(
        s.settings.instruction("friendly", "").unwrap(),
        "Talk like a pirate."
    );
    // The wheel's tag follows the new prompt; Translate's keeps naming the language.
    assert_eq!(s.blurb("friendly"), "Talk like a pirate.");
    let saved = Preferences::load(&dir.path().join("preferences.json")).unwrap();
    assert!(saved.edited("friendly"));
    // A prompt that can't be kept stays open with the reason, and nothing changes.
    s.open_prompt("translate");
    s.prompt_text = TextEdit::new("Translate it");
    s.save_prompt();
    assert_eq!(s.prompt_for.as_deref(), Some("translate"));
    assert!(s.status.contains("{language}"));
    assert!(!s.settings.edited("translate"));
    s.close_prompt();
    // Restore default forgets the edit.
    s.open_prompt("friendly");
    s.restore_prompt();
    assert!(!s.settings.edited("friendly") && s.prompt_for.is_none());
    // Only built-in actions with a prompt open.
    s.open_prompt("custom");
    assert!(s.prompt_for.is_none());
}
