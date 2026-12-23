//! App flow tests. The ignored one edits a real document and needs a foreground TextEdit window.
use super::*;

/// What someone gets: the selection in the frontmost app goes to a signed-in AI, the answer goes in
/// and Undo takes it back. `WHEELAI_TEST_HOLDS` is a phrase the selection must hold, so nothing else
/// is ever touched. `WHEELAI_PROBE` picks the AI, `WHEELAI_TEST_ACTION` the action, and
/// `WHEELAI_TEST_PAUSE` the seconds to look at the edit before it is undone.
#[test]
#[ignore = "Rewrites the selected text in the frontmost app, then undoes it"]
fn frontmost_round_trip() {
    let var = |k: &str, or: &str| std::env::var(k).unwrap_or(or.into());
    let holds = std::env::var("WHEELAI_TEST_HOLDS").expect("WHEELAI_TEST_HOLDS");
    let mut tx = Transaction::begin(wheelai_platform::capture(&[]).unwrap()).unwrap();
    assert!(tx.text().contains(&holds), "another text is selected");
    let rich = tx.rich();
    let marked = |r: &wheelai_core::Rich| r.marked().to_string();
    eprintln!(
        "Read:\n{}",
        rich.as_ref().map_or("as plain text".into(), marked)
    );
    let cancel = AtomicBool::new(false);
    let ai = var("WHEELAI_PROBE", "codex");
    let kind = ai::Kind::ALL.into_iter().find(|k| k.id() == ai).unwrap();
    let account = ai::account(kind, &cancel).unwrap();
    let action = var("WHEELAI_TEST_ACTION", "rephrase");
    let instruction = Preferences::default()
        .instruction(&action, "French")
        .unwrap();
    let start = Instant::now();
    let answer = ai::rewrite(
        kind,
        ai::cheapest(&account.models).unwrap(),
        &instruction,
        tx.text(),
        rich.as_ref(),
        wheelai_core::condenses(&action),
        &cancel,
    );
    let answer = answer.unwrap();
    eprintln!("Answered in {:?}:\n{}", start.elapsed(), answer.text);
    assert_eq!(
        answer.html.is_some(),
        rich.is_some(),
        "its formatting is gone"
    );
    assert!(tx.writable(), "offered to copy instead");
    let start = Instant::now();
    let undo = tx.apply(&answer, 60).unwrap();
    eprintln!("Placed in {:?}", start.elapsed());
    std::thread::sleep(Duration::from_secs(
        var("WHEELAI_TEST_PAUSE", "0").parse().unwrap(),
    ));
    let start = Instant::now();
    let back = undo.restore();
    eprintln!("Undone in {:?}: {back:?}", start.elapsed());
    ai::shutdown();
    back.unwrap();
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
fn window_opens_larger_than_its_floor_and_both_fit_the_screen() {
    assert_eq!(first_window(None), WINDOW);
    assert_eq!(min_window(None), SMALLEST);
    assert!(WINDOW.0 > SMALLEST.0 && WINDOW.1 > SMALLEST.1);
    assert_eq!(first_window(Some((2560., 1400.))), WINDOW);
    assert_eq!(min_window(Some((2560., 1400.))), SMALLEST);
    // A 13-inch laptop with the Dock shown: both give way in height to fit.
    assert_eq!(first_window(Some((1440., 780.))), (1200., 732.));
    assert_eq!(min_window(Some((1440., 780.))), (1080., 732.));
    // 1080p at 150 %, taskbar left out: the height gives way so the window still fits.
    assert_eq!(min_window(Some((1280., 672.))), (1080., 624.));
    assert_eq!(first_window(Some((1280., 672.))), (1200., 624.));
    // 1366 × 768 at 100 %: both narrow to the screen as well.
    assert_eq!(first_window(Some((1366., 728.))), (1200., 680.));
    assert_eq!(min_window(Some((1366., 728.))), (1080., 680.));
    // A screen narrower than the floor: the width gives way too.
    assert_eq!(min_window(Some((1000., 728.))), (984., 680.));
    assert_eq!(min_window(Some((300., 200.))), (420., 400.));
}

pub(crate) fn ready(model: &str, usage: Option<ai::Usage>) -> providers::Link {
    providers::Link::Ready(ai::Account {
        label: String::new(),
        models: vec![ai::Model {
            id: model.into(),
            name: model.into(),
            detail: String::new(),
            cost: 0,
            efforts: vec![],
            fast: false,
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
    s.rest(OpenRouter, ai::Why::Busy);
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
fn codex_hurries_only_when_asked_to() {
    let (mut s, _dir) = scratch_state();
    s.settings.ais = vec![wheelai_core::Ai::new(ai::Kind::Codex.id())];
    s.links[ai::Kind::Codex.index()] = ready("gpt-6-luna", None);
    let asks = |s: &State| s.route().unwrap()[0].1.fast;
    // A model that offers no faster answers is never asked for them.
    s.settings.fast_codex = true;
    assert!(!s.can_hurry() && !asks(&s));
    if let providers::Link::Ready(a) = &mut s.links[ai::Kind::Codex.index()] {
        a.models[0].fast = true
    }
    assert!(s.can_hurry() && asks(&s));
    s.settings.fast_codex = false;
    assert!(s.can_hurry() && !asks(&s));
}
#[test]
fn the_anthropic_sign_in_stands_beside_the_key_and_leaves_it_alone() {
    use ai::Kind::{Anthropic, AnthropicSignIn};
    let (mut s, _dir) = scratch_state();
    s.settings.free_first = false;
    // `ant` isn't asked for anything until the sign-in is on the list.
    s.settings.ais = vec![wheelai_core::Ai::new(Anthropic.id())];
    assert!(s.looked_at(Anthropic) && !s.looked_at(AnthropicSignIn));
    s.settings.ais = vec![
        wheelai_core::Ai::new(AnthropicSignIn.id()),
        wheelai_core::Ai::new(Anthropic.id()),
    ];
    assert_eq!(s.looked_at(AnthropicSignIn), AnthropicSignIn.offered());
    let kinds = |s: &State| {
        s.route()
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    // Signed out, it hands actions to the key below it.
    s.links[AnthropicSignIn.index()] =
        providers::Link::Failed(ai::Why::SignedOut.say("Sign in to Anthropic"));
    s.links[Anthropic.index()] = ready("claude-haiku-5-5", None);
    assert_eq!(kinds(&s), [Anthropic]);
    s.links[AnthropicSignIn.index()] = ready("claude-haiku-5-5", None);
    if AnthropicSignIn.offered() {
        assert_eq!(kinds(&s), [AnthropicSignIn, Anthropic]);
    } else {
        assert_eq!(s.listed(), [Anthropic]);
    }
    // Taking it off the list keeps the key entry as it was.
    s.remove_ai(AnthropicSignIn);
    assert_eq!(s.listed(), [Anthropic]);
    assert!(matches!(s.link(Anthropic), providers::Link::Ready(_)));
}
#[test]
fn an_ai_app_is_looked_at_only_once_its_on_the_list() {
    use ai::{Door, Kind};
    let (mut s, _dir) = scratch_state();
    s.settings.ais = vec![wheelai_core::Ai::new(Kind::OpenRouter.id())];
    for kind in Kind::ALL {
        assert_eq!(s.looked_at(kind), kind.door() != Door::App, "{kind:?}");
    }
    for kind in [Kind::Codex, Kind::Copilot, Kind::Antigravity] {
        s.settings.ais.push(wheelai_core::Ai::new(kind.id()));
        assert!(s.looked_at(kind), "{kind:?}");
    }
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
    let busy = ai::Why::Busy.say("OpenRouter is busy. Try again soon.");
    let limit = ai::Why::Limit.say("Codex usage limit reached. Try again later.");
    assert_eq!(last_word(&[(Codex, limit), (OpenRouter, busy)]), busy);
    let sign = ai::Why::SignedOut.say("Sign in to OpenRouter");
    assert_eq!(last_word(&[(OpenRouter, sign), (Codex, limit)]), sign);
    let kept = "Important details changed. Original kept.".into();
    assert_eq!(last_word(&[(OpenRouter, busy), (Codex, kept)]), kept);
}
/// A state whose preferences go to a throwaway folder, never the real file.
pub(crate) fn scratch_state() -> (State, tempfile::TempDir) {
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
    assert_eq!(
        s.prompt_text.text,
        wheelai_core::default_prompt("friendly").unwrap()
    );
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
    s.open_prompt("pause");
    assert!(s.prompt_for.is_none());
}
/// Starts a counted run of `id` in the Try it field, as a shortcut would.
fn counted_try(s: &mut State, id: &str) {
    local(s, "keep this. fix me. keep that.", 11, 18);
    s.local = Some(workflow::Local::new(11, "fix me."));
    s.count_began(id, wheelai_core::Start::Shortcut);
    s.doing = (id.into(), String::new());
    s.count_start("fix me.");
}
#[test]
fn runs_are_counted_as_numbers_and_undo_takes_them_back() {
    let (mut s, _dir) = scratch_state();
    counted_try(&mut s, "rephrase");
    s.finish_for_test("Fixed it now.");
    let day = s.tally.stats.total.clone();
    let a = &day.actions["rephrase"];
    assert_eq!(
        (a.replaced, a.kept),
        (1, 0),
        "Try it is practice, never time saved"
    );
    assert_eq!((day.words_in, day.words_out), (2, 3));
    assert_eq!(day.starts.try_it, 1);
    s.restore();
    assert_eq!(s.tally.stats.total.actions["rephrase"].undone, 1);
    // A run stopped before its answer counts as cancelled, once.
    counted_try(&mut s, "shorten");
    s.cancel();
    s.cancel();
    assert_eq!(s.tally.stats.total.actions["shorten"].cancelled, 1);
    // Why every AI failed.
    for (why, id) in [
        (ai::Why::Unchanged, "grammar"),
        (ai::Why::SignedOut, "friendly"),
        (ai::Why::Other, "expand"),
    ] {
        counted_try(&mut s, id);
        s.count_failed(why);
    }
    let t = &s.tally.stats.total.actions;
    assert_eq!(
        (
            t["grammar"].no_change,
            t["friendly"].failed,
            t["expand"].refused
        ),
        (1, 1, 1)
    );
    // Each AI's part, except a cancelled try.
    s.settings.ais = ["codex", "copilot"].map(wheelai_core::Ai::new).into();
    s.count_ais(&[
        (ai::Kind::Codex, Err(ai::Why::Limit), 10),
        (ai::Kind::Copilot, Ok(()), 1200),
        (ai::Kind::Groq, Err(ai::Why::Cancelled), 5),
    ]);
    let ais = &s.tally.stats.total.ais;
    assert_eq!(ais["codex"].unavailable, 1);
    assert_eq!((ais["copilot"].answered, ais["copilot"].ms), (1, 1200));
    assert!(!ais.contains_key("groq"));
    // Nothing is counted while stats are off, and what's there stays.
    s.settings.keep_usage = false;
    counted_try(&mut s, "professional");
    s.finish_for_test("Polished.");
    assert!(!s.tally.stats.total.actions.contains_key("professional"));
    assert_eq!(s.tally.stats.total.actions["rephrase"].replaced, 1);
    // Clear empties it.
    s.clear_usage().unwrap();
    assert!(s.tally.stats.total.actions.is_empty());
}
#[test]
fn usage_figures_read_plainly() {
    use insights_page::{commas, comparison, saved_words};
    assert_eq!(saved_words(59_999), "Less than a minute");
    assert_eq!(saved_words(165_000), "About 2 min");
    assert_eq!(saved_words(38 * 60_000 + 59_000), "About 38 min");
    assert_eq!(saved_words(70 * 60_000), "About 1 h 10 min");
    assert_eq!(saved_words(120 * 60_000), "About 2 h");
    assert_eq!(saved_words(12 * 3_600_000 + 1), "About 12 hours");
    assert_eq!(commas(0), "0");
    assert_eq!(commas(3410), "3,410");
    assert_eq!(commas(1_234_567), "1,234,567");
    assert_eq!(comparison(499), None);
    assert_eq!(comparison(1_750).as_deref(), Some("about 7 pages"));
    assert_eq!(comparison(50_000).as_deref(), Some("as much as a novella"));
}
#[test]
fn the_create_action_dialog_saves_to_the_library_and_the_wheel() {
    use crate::action_form::Origin;
    let (mut s, _dir) = scratch_state();
    s.settings.wheel.truncate(5);
    // From the wheel's Add, a new action goes on the wheel, its instruction tidied.
    s.create_action(Origin::Wheel);
    assert!(s.form.as_ref().unwrap().on_wheel);
    s.name = TextEdit::new("Say yes");
    s.instruction = TextEdit::new("Reply yes.\r\nAsk one question.  ");
    s.save_action();
    assert!(s.form.is_none());
    let mine = s.settings.saved.last().unwrap().clone();
    assert_eq!(mine.instruction, "Reply yes.\nAsk one question.");
    assert_eq!(s.settings.wheel.last(), Some(&mine.id));
    // From the Library it's only saved there, unless the switch is turned on.
    s.create_action(Origin::Library);
    assert!(!s.form.as_ref().unwrap().on_wheel);
    s.name = TextEdit::new("Haiku");
    s.instruction = TextEdit::new("Turn it into a haiku.");
    s.save_action();
    assert_eq!((s.settings.saved.len(), s.settings.wheel.len()), (2, 6));
    // A problem keeps the dialog open, saying why, and changes nothing.
    s.create_action(Origin::Library);
    s.save_action();
    assert_eq!(
        s.form.as_ref().unwrap().error,
        Some("Give the action a name")
    );
    s.close_form();
    assert_eq!(s.settings.saved.len(), 2);
    // Editing takes it off the wheel, and the rest close up.
    s.edit_action(&mine.id);
    assert!(s.form.as_ref().unwrap().on_wheel);
    assert_eq!(s.name.text, "Say yes");
    s.form.as_mut().unwrap().on_wheel = false;
    s.save_action();
    assert!(!s.settings.wheel.contains(&mine.id));
    // From a full wheel, Add only saves to the library.
    while s.settings.wheel.len() < wheelai_core::WHEEL_MAX {
        let next = s
            .settings
            .actions()
            .into_iter()
            .map(|a| a.0)
            .find(|id| s.settings.wheelable(id) && !s.settings.wheel.contains(id))
            .unwrap();
        s.settings.wheel.push(next)
    }
    s.create_action(Origin::Wheel);
    assert!(!s.form.as_ref().unwrap().on_wheel);
}
#[test]
fn the_actions_page_adds_moves_and_removes_wheel_actions() {
    let (mut s, _dir) = scratch_state();
    s.settings.wheel = vec!["rephrase".into(), "shorten".into()];
    s.edit_wheel(|p| p.add_to_wheel("grammar"));
    assert_eq!(s.settings.wheel, ["rephrase", "shorten", "grammar"]);
    // A keyboard move goes a place at a time and stops at the ends.
    s.step_wheel("grammar", true);
    s.step_wheel("rephrase", true);
    assert_eq!(s.settings.wheel, ["rephrase", "grammar", "shorten"]);
    s.step_wheel("shorten", false);
    assert_eq!(s.settings.wheel, ["rephrase", "grammar", "shorten"]);
    // Removing leaves the action in the library; the last one stays.
    s.edit_wheel(|p| p.remove_from_wheel("grammar"));
    s.edit_wheel(|p| p.remove_from_wheel("shorten"));
    s.edit_wheel(|p| p.remove_from_wheel("rephrase"));
    assert_eq!(s.settings.wheel, ["rephrase"]);
    assert_eq!(s.status, "The wheel needs at least one action");
    assert!(s.settings.actions().iter().any(|a| a.0 == "grammar"));
}
/// A window that never stops drawing never gives its graphics memory back, so a page may not
/// keep an endless loop. Spinners are the exception: they end with the work they wait for.
#[test]
fn every_page_comes_to_rest() {
    use ai::Kind;
    for tab in [
        Tab::Home,
        Tab::History,
        Tab::Actions,
        Tab::Ai,
        Tab::Insights,
        Tab::Shortcuts,
        Tab::Settings,
        Tab::About,
    ] {
        for (done, paused) in [(true, false), (true, true), (false, false)] {
            let (mut s, _dir) = scratch_state();
            s.settings.onboarding_done = done;
            s.settings.ais = vec![wheelai_core::Ai::new(Kind::Codex.id())];
            s.links[Kind::Codex.index()] = ready("gpt-6-luna", None);
            (s.trusted, s.paused, s.tab) = (done, paused, tab);
            s.login = login::Login::Off;
            let mut r = rune::Runtime::new(s, views::view, (1200., 860.), rune::Env::new(true, 1.));
            r.frame(0.);
            for _ in 0..360 {
                r.frame(1. / 60.);
            }
            let page = tab as usize;
            assert!(
                !r.animating(),
                "page {page}, set up {done}, paused {paused}"
            );
        }
    }
}
#[test]
fn hiding_the_icon_is_kept_and_a_reset_brings_it_back() {
    let (mut s, dir) = scratch_state();
    let file = dir.path().join("preferences.json");
    let saved = || std::fs::read_to_string(&file).unwrap();
    s.change(|p| p.menu_icon = false);
    assert_eq!(s.status, "Saved");
    assert!(!Preferences::load(&file).unwrap().menu_icon);
    s.change(|p| *p = Preferences::default());
    assert!(Preferences::load(&file).unwrap().menu_icon);
    // Left out while it shows, so files from before it read, and are written, unchanged.
    assert!(!saved().contains("menu_icon"));
}
/// A state with something of each kind Reset deletes, and whether the keys were.
fn lived_in() -> (State, tempfile::TempDir) {
    let (mut s, dir) = scratch_state();
    s.settings.personality = "Calm".into();
    s.settings.ais = ["codex", "copilot"].map(wheelai_core::Ai::new).into();
    counted_try(&mut s, "rephrase");
    s.finish_for_test("Fixed it now.");
    s.keep_result(&"Kept".into(), None, true);
    s.history.ask = Some(history::Ask::Reset);
    (s, dir)
}
#[test]
fn a_reset_that_fails_deletes_nothing() {
    let (mut s, _dir) = lived_in();
    s.location = None;
    let done = s.reset_with(|| panic!("the keys went"));
    assert!(done.is_err());
    assert_eq!(s.settings.personality, "Calm");
    assert_eq!(s.tally.stats.total.actions["rephrase"].replaced, 1);
    assert_eq!(s.history.kept.items().len(), 1);
    // Removing an AI that way leaves it on the list too.
    s.remove_ai(ai::Kind::Copilot);
    assert_eq!(s.settings.ais.len(), 2);
    assert!(s.status.starts_with("Settings unavailable"));
}
#[test]
fn a_reset_deletes_all_it_can_and_says_what_stayed() {
    let (mut s, dir) = lived_in();
    let done = s.reset_with(|| Err("Couldn't remove the key"));
    assert_eq!(done, Err("Couldn't remove the key"));
    assert!(s.settings == Preferences::default());
    assert!(s.tally.stats.total.actions.is_empty() && s.history.kept.items().is_empty());
    let saved = Preferences::load(&dir.path().join("preferences.json")).unwrap();
    assert!(saved == Preferences::default());
    assert_eq!(s.reset_with(|| Ok(())), Ok(()));
}
#[test]
fn opening_at_login_is_on_until_someone_says_otherwise() {
    use login::Login;
    let (mut s, _dir) = scratch_state();
    s.settings = Preferences::default();
    // A new install isn't a login item yet; that's no one's choice.
    s.login_seen(Login::Off);
    assert_eq!(s.login, Login::Off);
    assert!(s.settings.login);
    // Switched off by hand during the first run, it stays off at the end.
    s.login_set(Login::Off);
    assert!(!s.settings.login);
    // Afterwards the preference follows the system, both ways.
    s.settings.onboarding_done = true;
    s.login_seen(Login::On);
    assert!(s.settings.login);
    s.login_seen(Login::Off);
    assert!(!s.settings.login);
}
#[test]
fn the_wheel_turns_to_the_row_under_the_pointer() {
    let (mut s, _dir) = scratch_state();
    s.point_at("shorten", true);
    // The pointer reaches the next row before it's said to have left this one.
    s.point_at("grammar", true);
    s.point_at("shorten", false);
    assert_eq!(s.wheel_at.as_deref(), Some("grammar"));
    s.point_at("grammar", false);
    assert_eq!(s.wheel_at, None);
}
#[test]
fn orbit_rests_while_another_app_is_in_front() {
    let (mut s, _dir) = scratch_state();
    let due = |s: &mut State| s.beaten = Instant::now() - Duration::from_secs(60);
    due(&mut s);
    assert!(!s.beat(), "blinked in a window nobody is using");
    // It's still due, so Orbit blinks as soon as the window is in use again.
    let mut r = rune::Runtime::new(s, views::view, (1200., 860.), rune::Env::new(true, 1.));
    r.frame(0.);
    r.window_focus(true);
    r.frame(1. / 60.);
    r.update(|s, _| assert!(s.beat(), "didn't blink in the window in use"));
    r.window_focus(false);
    r.frame(1. / 60.);
    r.update(move |s, _| {
        due(s);
        assert!(!s.beat(), "kept blinking behind another app");
        // The wheel shows over other apps, so it keeps its beat without redrawing the window.
        s.stage = workflow::Stage::Picking;
        assert!(!s.beat());
        assert!(s.beaten.elapsed() < Duration::from_secs(1));
    });
}
/// A state whose update was asked for from the menu and is downloading.
fn downloading() -> (State, tempfile::TempDir) {
    let (mut s, dir) = scratch_state();
    s.settings.floating = false;
    s.update = update::Update::Checking;
    s.check_update(update::Ask::Menu);
    assert_eq!(s.stage, workflow::Stage::Updating);
    s.update_step(update::Update::Downloading("9.9.9".into(), Some(0)));
    (s, dir)
}
#[test]
fn an_update_shows_its_progress_until_it_is_ready() {
    use update::Update;
    use workflow::Stage;
    let (mut s, _dir) = downloading();
    s.update_step(Update::Downloading("9.9.9".into(), Some(45)));
    let words = s.update_words.as_ref().unwrap().get();
    assert_eq!(&*words, "Downloading WheelAI 9.9.9… 45%");
    // It outlasts the seconds a message gets.
    s.since = Instant::now().checked_sub(Duration::from_secs(60)).unwrap();
    s.tick();
    assert_eq!(s.stage, Stage::Updating);
    s.update_step(Update::Installing("9.9.9".into()));
    assert_eq!(s.stage, Stage::Updating);
    s.update_step(Update::Ready("9.9.9".into()));
    assert_eq!(s.stage, Stage::Fix);
}
#[test]
fn hidden_progress_stays_away_until_the_result_or_another_click() {
    use update::Update;
    use workflow::Stage;
    let (mut s, _dir) = downloading();
    s.hide_update();
    s.tick();
    s.update_step(Update::Installing("9.9.9".into()));
    s.tick();
    assert_eq!(s.stage, Stage::Hidden);
    s.check_update(update::Ask::Menu);
    assert_eq!(s.stage, Stage::Updating);
    s.hide_update();
    s.update_step(Update::Failed("No luck"));
    assert_eq!(s.stage, Stage::Note);
}
#[test]
fn an_update_waits_for_an_action_to_finish() {
    use update::Update;
    use workflow::Stage;
    let (mut s, _dir) = downloading();
    for busy in [Stage::Picking, Stage::Busy, Stage::Done, Stage::Result] {
        s.stage = busy;
        s.since = Instant::now();
        s.update_step(Update::Downloading("9.9.9".into(), Some(50)));
        s.update_step(Update::Installing("9.9.9".into()));
        s.check_update(update::Ask::Menu);
        s.tick();
        assert_eq!(s.stage, busy);
        s.hide();
        s.tick();
        assert_eq!(s.stage, Stage::Updating, "after {busy:?}");
        s.update_step(Update::Downloading("9.9.9".into(), Some(50)));
    }
    // One that finished meanwhile says so afterwards, once.
    s.stage = Stage::Busy;
    s.update_step(Update::Ready("9.9.9".into()));
    assert_eq!(s.stage, Stage::Busy);
    s.hide();
    s.tick();
    assert_eq!(s.stage, Stage::Fix);
    s.hide();
    s.tick();
    assert_eq!(s.stage, Stage::Hidden);
}
#[test]
fn an_update_nobody_asked_for_stays_quiet() {
    use update::{Ask, Update};
    use workflow::Stage;
    let (mut s, _dir) = scratch_state();
    s.settings.floating = false;
    for ask in [Ask::Timer, Ask::Settings] {
        s.update = Update::Checking;
        s.update_ask = ask;
        s.stage = Stage::Note;
        s.check_update(ask);
        assert_eq!(s.stage, Stage::Note, "took a message's place");
        s.stage = Stage::Hidden;
        s.update_step(Update::Downloading("9.9.9".into(), None));
        s.tick();
        s.update_step(Update::Ready("9.9.9".into()));
        s.tick();
        assert_eq!(s.stage, Stage::Hidden);
    }
}
/// Checking one AI's key takes seconds; another AI's box opened meanwhile keeps what's typed.
#[test]
fn a_key_check_leaves_another_ais_box_alone() {
    use ai::Kind::{Groq, Mistral, OpenAi};
    let (mut s, _dir) = scratch_state();
    s.settings.ais = [Groq, Mistral, OpenAi]
        .map(|k| wheelai_core::Ai::new(k.id()))
        .into();
    let begin = |s: &mut State, kind| {
        s.ask_key(kind);
        let mine = Arc::new(());
        s.key.check = Some(mine.clone());
        mine
    };
    let account = || match ready("a", None) {
        providers::Link::Ready(a) => Ok(a),
        _ => unreachable!(),
    };
    let first = begin(&mut s, Groq);
    s.ask_key(Mistral);
    s.key.address = TextEdit::new("typed");
    s.key_checked(Groq, &first, account());
    assert!(matches!(s.link(Groq), providers::Link::Ready(_)));
    assert_eq!(s.key.kind, Some(Mistral));
    assert_eq!(s.key.address.text, "typed");
    // A refusal doesn't show under the wrong AI either, nor end that one's own check.
    let second = begin(&mut s, OpenAi);
    s.key_checked(
        Mistral,
        &first,
        Err(ai::Why::KeyRefused.say("Mistral's key was refused")),
    );
    assert!(s.key.error.is_none() && s.key.check.is_some());
    s.key_checked(
        OpenAi,
        &second,
        Err(ai::Why::KeyRefused.say("OpenAI's key was refused")),
    );
    assert!(s.key.error.is_some() && s.key.check.is_none());
    let third = begin(&mut s, OpenAi);
    s.key_checked(OpenAi, &third, account());
    assert_eq!(s.key.kind, None);
}
/// Nothing tells anyone to press a shortcut that isn't there.
#[test]
fn words_about_the_wheel_follow_its_shortcut() {
    let (mut s, _dir) = scratch_state();
    assert_eq!(views::opener(&s, true).0, "press");
    assert!(views::opener(&s, true).1.is_some());
    s.settings.bindings.clear();
    s.settings.floating = true;
    assert_eq!(
        views::opener(&s, true),
        ("click the button beside it", None)
    );
    let (words, keys) = views::opener(&s, false);
    assert!(words.starts_with("open the wheel") && keys.is_none());
    s.settings.floating = false;
    assert_eq!(views::opener(&s, true).0, words);
}
