//! The overlay's keys: what each does on the wheel, in Search and in the language picker.
use super::*;

/// The overlay with the wheel and library WheelAI comes with, talking to an app that isn't
/// running, so nothing it asks for happens.
fn panel(mode: Mode) -> Panel {
    let spec = rune::AppSpec::new("Test", (1., 1.), State::new, crate::views::view);
    let mut p = Panel::new(rune::App::new(spec).handle(), mode);
    p.offer(Choices::of(&Preferences::default(), |_| String::new()));
    p
}
/// Runs `f` with what a key press gets.
fn with(p: Panel, f: impl FnOnce(&mut Panel, &mut Tx)) {
    let mut r = rune::Runtime::new(p, |_, _| el(), (400., 400.), rune::Env::new(true, 1.));
    r.frame(0.);
    r.update(f)
}
fn plain(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: rune::Mods::NONE,
    }
}
fn text_key(t: &str) -> KeyEvent {
    plain(Key::Text(t.into()))
}
/// ↓, ↑ and the rest as the field gets them, before it edits with them.
fn code(key: Code, pressed: bool) -> PhysicalInput {
    PhysicalInput::Key {
        key,
        pressed,
        repeat: false,
        mods: rune::Mods::NONE,
        consumed_mods: rune::Mods::NONE,
        text: None,
    }
}

#[test]
fn each_search_starts_at_its_best_match() {
    let mut p = panel(Mode::Input("translate".into()));
    p.recent = vec!["Tamil".into(), "Spanish".into()];
    p.step(true);
    p.step(true);
    assert_eq!(p.picked(), 2);
    // Typing highlights the best match again.
    p.input = TextEdit::new("fr");
    assert_eq!(p.picked(), 0);
    p.input = TextEdit::new("");
    assert_eq!(p.picked(), 2);
    // Opened again, or as Search, it starts from the top.
    p.search_for("");
    assert_eq!(p.picked(), 0);
    assert_eq!(p.choices()[p.picked()], "Tamil");
}
#[test]
fn every_step_key_goes_all_the_way_round() {
    let press = |key, shift| KeyEvent {
        key,
        mods: rune::Mods {
            shift,
            ..rune::Mods::NONE
        },
    };
    for n in [3, 7, 9] {
        for (key, shift, on) in [
            (Key::Right, false, true),
            (Key::Down, false, true),
            (Key::Tab, false, true),
            (Key::Left, false, false),
            (Key::Up, false, false),
            (Key::Tab, true, false),
        ] {
            // Pressed n times from the top, a key visits every place once and comes back,
            // never stopping at a side.
            let (mut at, mut seen) = (0, vec![]);
            for _ in 0..n {
                let next = around(&press(key.clone(), shift), at, n);
                assert_eq!(next, if on { (at + 1) % n } else { (at + n - 1) % n });
                at = next;
                seen.push(at);
            }
            assert_eq!(at, 0, "{key:?} {n}");
            seen.sort();
            assert_eq!(seen, (0..n).collect::<Vec<_>>(), "{key:?} {n}");
        }
    }
}
#[test]
fn typing_on_the_wheel_searches_but_shortcuts_dont() {
    let with = |t: &str, mods| KeyEvent {
        key: Key::Text(t.into()),
        mods,
    };
    assert_eq!(typed(&with("r", rune::Mods::NONE)), Some("r"));
    assert_eq!(typed(&with("É", rune::Mods::NONE)), Some("É"));
    let cmd = rune::Mods {
        cmd: true,
        ..rune::Mods::NONE
    };
    let ctrl = rune::Mods {
        ctrl: true,
        ..rune::Mods::NONE
    };
    // ⌘C, the wheel shortcut's Space, a bare Space and arrows type nothing.
    assert_eq!(typed(&with("c", cmd)), None);
    assert_eq!(typed(&with(" ", ctrl)), None);
    assert_eq!(typed(&with(" ", rune::Mods::NONE)), None);
    assert_eq!(
        typed(&KeyEvent {
            key: Key::Left,
            mods: rune::Mods::NONE
        }),
        None
    );
}
#[test]
fn any_deliberate_key_closes_a_wheel_message() {
    let plain = |key| KeyEvent {
        key,
        mods: rune::Mods::NONE,
    };
    let ctrl = rune::Mods {
        ctrl: true,
        cmd: true,
        ..rune::Mods::NONE
    };
    assert!(closes_note(&plain(Key::Enter)));
    assert!(closes_note(&plain(Key::Text("1".into()))));
    assert!(closes_note(&plain(Key::Down)));
    // The shortcut repeating while held, or its Space after the modifier is let go.
    assert!(!closes_note(&KeyEvent {
        key: Key::Text(" ".into()),
        mods: ctrl
    }));
    assert!(!closes_note(&plain(Key::Text(" ".into()))));
    assert!(!closes_note(&plain(Key::Command('r'))));
    assert!(!closes_note(&KeyEvent {
        key: Key::Enter,
        mods: ctrl
    }));
}
#[test]
fn a_number_picks_its_place_on_the_wheel() {
    with(panel(Mode::Wheel), |p, tx| {
        let n = p.actions.len();
        assert!(key(p, &text_key("3"), tx));
        assert_eq!((p.at, matches!(p.mode, Mode::Wheel)), (2, true));
        // A number past the last place does nothing, and never starts a search.
        assert!(n + 2 < 10 && key(p, &text_key("0"), tx));
        assert_eq!((p.at, matches!(p.mode, Mode::Wheel)), (2, true));
        // The last place is Search.
        assert!(key(p, &text_key(&(n + 2).to_string()), tx));
        assert!(matches!(p.mode, Mode::Search) && p.input.text.is_empty());
    });
}
#[test]
fn step_keys_turn_the_wheel_and_return_opens_search() {
    with(panel(Mode::Wheel), |p, tx| {
        assert!(key(p, &plain(Key::Right), tx) && p.at == 1);
        assert!(key(p, &plain(Key::Up), tx) && p.at == 0);
        // One step back from the top is Search.
        assert!(key(p, &plain(Key::Left), tx));
        assert_eq!(p.at, p.places() - 1);
        assert!(key(p, &plain(Key::Enter), tx));
        assert!(matches!(p.mode, Mode::Search));
    });
}
#[test]
fn a_letter_on_the_wheel_starts_a_search_with_it() {
    with(panel(Mode::Wheel), |p, tx| {
        assert!(key(p, &text_key("s"), tx));
        assert!(matches!(p.mode, Mode::Search));
        assert_eq!(p.input.text, "s");
        assert_eq!(p.chosen(), Some(("shorten".into(), String::new())));
    });
    // A shortcut held on the wheel is left alone.
    with(panel(Mode::Wheel), |p, tx| {
        let mods = rune::Mods {
            cmd: true,
            ..rune::Mods::NONE
        };
        let copy = KeyEvent {
            key: Key::Text("c".into()),
            mods,
        };
        assert!(!key(p, &copy, tx) && matches!(p.mode, Mode::Wheel));
    });
}
#[test]
fn arrows_move_the_highlight_in_search_and_stop_at_its_ends() {
    with(panel(Mode::Search), |p, tx| {
        let all = p.results().len();
        assert!(all > 2);
        assert!(picker_key(p, &code(Code::ArrowUp, true), tx) && p.picked() == 0);
        for _ in 0..all + 3 {
            assert!(picker_key(p, &code(Code::ArrowDown, true), tx));
        }
        assert_eq!(p.picked(), all - 1);
        assert!(p.chosen().is_some());
        // The keys' release is taken too; the letters are the field's.
        assert!(picker_key(p, &code(Code::ArrowDown, false), tx));
        assert_eq!(p.picked(), all - 1);
        assert!(!picker_key(p, &code(Code::KeyA, true), tx));
        // Nothing found, nothing to run.
        p.search_for("zzzz");
        assert!(picker_key(p, &code(Code::ArrowDown, true), tx));
        assert_eq!(p.chosen(), None);
    });
}
#[test]
fn return_in_the_language_picker_takes_the_highlighted_or_typed_language() {
    let mut p = panel(Mode::Input("translate".into()));
    p.recent = vec!["Tamil".into(), "Spanish".into()];
    with(p, |p, tx| {
        let runs = |lang: &str| Some(("translate".to_string(), lang.to_string()));
        assert_eq!(p.chosen(), runs("Tamil"));
        assert!(picker_key(p, &code(Code::ArrowDown, true), tx));
        assert_eq!(p.chosen(), runs("Spanish"));
        p.input = TextEdit::new("Klingon");
        assert_eq!(p.chosen(), runs("Klingon"));
    });
}

/// Where each frame of the first half second draws the element `key` as `p` turns to `mode`.
fn opening(p: Panel, mode: Mode, key: &str) -> Vec<f32> {
    open(&mut window(p), mode, key)
}
fn window(p: Panel) -> rune::Runtime<Panel> {
    let env = rune::Env::new(true, 1.);
    let mut r = rune::Runtime::new(p, view, (440., 440.), env);
    r.frame(0.);
    r
}
fn open(r: &mut rune::Runtime<Panel>, mode: Mode, key: &str) -> Vec<f32> {
    let step = 1. / 120.;
    r.update(|p, tx| {
        tx.animated();
        p.mode = mode
    });
    let mut at = vec![];
    for _ in 0..60 {
        r.frame(step);
        let e = r.elements().into_iter().find(|e| e.path.ends_with(key));
        at.push(e.unwrap().rect[0]);
    }
    at
}
#[test]
fn the_wheel_grows_in_its_own_place_each_time_it_opens() {
    // The first time it's hidden behind the floating button; then nothing is left of the last.
    for before in [Mode::Floating, Mode::Gone] {
        let at = opening(panel(before), Mode::Wheel, "disc");
        let (first, last) = (at[0], at[59]);
        assert!((last - 70.).abs() < 0.5, "it rests at {last}");
        // It starts a little smaller, round the same centre, and never flies in.
        assert!(
            first - last > 10. && first - last < 25.,
            "starts at {first}"
        );
    }
    let mut p = panel(Mode::Gone);
    p.list = true;
    let at = opening(p, Mode::Wheel, "list");
    assert!(at.iter().all(|x| (x - at[59]).abs() < 25.), "{at:?}");
}
#[test]
fn a_wheel_closed_without_a_pick_opens_again_from_the_start() {
    let mut r = window(panel(Mode::Gone));
    let first = open(&mut r, Mode::Wheel, "disc");
    for _ in 0..2 {
        // Its window is hidden by now, so no time passes for it until it shows again.
        r.update(Panel::clear);
        r.frame(0.);
        assert_eq!(open(&mut r, Mode::Wheel, "disc"), first);
    }
}
