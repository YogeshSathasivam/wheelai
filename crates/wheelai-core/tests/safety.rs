use std::{cell::Cell, rc::Rc};
use wheelai_core::*;
struct Draft {
    revision: Rc<Cell<usize>>,
    at: usize,
    text: String,
}
impl Selection for Draft {
    fn current(&self) -> bool {
        self.revision.get() == self.at
    }
    fn text(&self) -> &str {
        &self.text
    }
    fn replace(&self, value: &Edit) -> Check<Self> {
        assert!(self.current());
        self.revision.set(self.at + 1);
        Ok(Self {
            revision: self.revision.clone(),
            at: self.at + 1,
            text: value.text.clone(),
        })
    }
}
fn start() -> (Transaction<Draft>, Rc<Cell<usize>>) {
    let revision = Rc::new(Cell::new(0));
    let draft = Draft {
        revision: revision.clone(),
        at: 0,
        text: "வணக்கம் Paul 👋".into(),
    };
    (Transaction::begin(draft).unwrap(), revision)
}
#[test]
fn verified_undo() {
    let (tx, r) = start();
    let undo = tx.apply(&"Hi Paul 👋".into(), 8).unwrap();
    assert!(!undo.expired());
    undo.restore().unwrap();
    assert_eq!(r.get(), 2)
}
#[test]
fn late_result() {
    let (tx, r) = start();
    r.set(2);
    assert!(tx.apply(&"Hi Paul".into(), 8).is_err());
    assert_eq!(r.get(), 2)
}
#[test]
fn stale_undo() {
    let (tx, r) = start();
    let undo = tx.apply(&"Hi Paul".into(), 8).unwrap();
    r.set(3);
    assert!(undo.restore().is_err());
    assert_eq!(r.get(), 3)
}
#[test]
fn expiry() {
    let (tx, r) = start();
    let undo = tx.apply(&"Hi Paul".into(), 0).unwrap();
    assert!(undo.expired());
    assert!(undo.restore().is_err());
    assert_eq!(r.get(), 1)
}
#[test]
fn validation() {
    assert!(validate_text(&"🛞".repeat(10000)).is_ok());
    assert!(validate_text(&"x".repeat(10001)).is_err());
    for s in [
        "",
        "  ",
        "\0",
        "Here is your result",
        "OK 15",
        "ok",
        "ok 14",
        "ok 14 x@y.net",
    ] {
        assert!(validate_output("ok 14 x@y.com", s, false).is_err())
    }
    assert!(validate_output("ok 14 x@y.com", "OK 14 x@y.com", false).is_ok());
    assert!(validate_output("ok 14 x@y.com.", "Fine, 14 x@y.com", false).is_ok());
    assert!(validate_output("ok 14 x@y.com", "OK, 14", true).is_ok());
    assert!(validate_output("ok 14", "OK, 15", true).is_err());
    // Reformatted times and amounts keep their numbers; changed numbers still fail.
    assert!(validate_output("send it by 5pm", "Send it by 5 PM.", false).is_ok());
    assert!(validate_output("costs $1,200 on 3/4", "It costs $1,200 on 3/4.", false).is_ok());
    assert!(validate_output("send it by 5pm", "Send it by 6 PM.", false).is_err());
    // Shorthand digits are sounds; real values stay protected.
    assert!(
        validate_output(
            "pls check b4 the call",
            "Please check before the call.",
            false
        )
        .is_ok()
    );
    assert!(validate_output("use the v2 deck", "Use the deck.", false).is_err());
    assert!(validate_output("see https://a.b/c", "See https://a.b/d", false).is_err())
}
#[test]
fn persistence() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("prefs");
    let mut p = Preferences::load(&file).unwrap();
    p.save(&file).unwrap();
    assert_eq!(p, Preferences::load(&file).unwrap());
    p.tap_ms = 601;
    assert!(p.save(&file).is_err());
    assert_eq!(Preferences::load(&file).unwrap().tap_ms, 350);
    p.tap_ms = 200;
    p.bindings.push(p.bindings[0].clone());
    assert!(p.validate().is_err());
    std::fs::write(&file, "{}").unwrap();
    assert!(Preferences::load(&file).is_err());
}
/// A junction is a link on Windows too, and creating one needs no admin rights.
#[cfg(windows)]
#[test]
fn junction_refused() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real");
    std::fs::create_dir(&real).unwrap();
    std::fs::write(real.join("prefs"), "{}").unwrap();
    let link = d.path().join("prefs");
    let made = std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(&link)
        .arg(&real)
        .output()
        .unwrap();
    assert!(made.status.success());
    assert_eq!(
        Preferences::load(&link).unwrap_err(),
        "Unsafe preferences file"
    );
}
#[test]
fn catalog() {
    let mut p = Preferences::default();
    for (id, _) in &ACTIONS[2..] {
        assert!(p.instruction(id, "Tamil").is_ok())
    }
    p.saved.push(Saved {
        id: "user-1".into(),
        name: "Sample".into(),
        instruction: "Improve".into(),
        enabled: true,
        icon: String::new(),
    });
    p.wheel[0] = "user-1".into();
    p.validate().unwrap();
    // A chosen icon must be one WheelAI offers.
    p.saved[0].icon = "rocket-launch".into();
    p.validate().unwrap();
    p.saved[0].icon = "../../etc".into();
    assert!(p.validate().is_err());
    p.saved[0].icon = String::new();
    // An action saved before icons existed reads and writes without the field.
    let json = serde_json::to_string(&p.saved[0]).unwrap();
    assert!(!json.contains("icon"));
    let back: Saved = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p.saved[0]);
    p.unpin("user-1");
    p.saved.clear();
    p.validate().unwrap()
}
#[test]
fn ai_list() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("prefs");
    let mut p = Preferences::default();
    p.save(&file).unwrap();
    let mut saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("ais");
    let write = |extra: serde_json::Value| {
        let mut v = saved.clone();
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        std::fs::write(&file, v.to_string()).unwrap();
    };
    // A file from before the list: Copilot first with a model, and no backup.
    write(
        serde_json::json!({"provider": "copilot", "copilot_model": "gpt-6-luna", "fallback": false}),
    );
    let back = Preferences::load(&file).unwrap();
    assert_eq!(back.ais.len(), 1);
    assert_eq!(
        (back.ais[0].id.as_str(), back.model("copilot")),
        ("copilot", "gpt-6-luna")
    );
    // The next save writes only the list.
    back.save(&file).unwrap();
    let json = std::fs::read_to_string(&file).unwrap();
    assert!(json.contains(r#""ais""#) && !json.contains("provider") && !json.contains("fallback"));
    assert_eq!(Preferences::load(&file).unwrap(), back);
    // Old defaults: Codex first, Copilot as backup.
    write(serde_json::json!({}));
    let ids: Vec<_> = Preferences::load(&file)
        .unwrap()
        .ais
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(ids, ["codex", "copilot"]);
    write(serde_json::json!({"provider": "gemini"}));
    assert!(Preferences::load(&file).is_err());
    // Someone new has no AI and is looked for once; an emptied list stays empty.
    assert!(p.ais.is_empty() && p.find_ais);
    p.find_ais = false;
    p.save(&file).unwrap();
    assert_eq!(Preferences::load(&file).unwrap(), p);
    // Router-style model ids are allowed; duplicates and odd ids aren't.
    p.ais = vec![Ai::new("codex")];
    p.ais[0].model = "meta-llama/llama-4-scout:free".into();
    p.validate().unwrap();
    for bad in ["Bad Model", "a\"b"] {
        p.ais[0].model = bad.into();
        assert!(p.validate().is_err());
    }
    p.ais[0].model.clear();
    p.ais.push(Ai::new("codex"));
    assert!(p.validate().is_err());
    p.ais = vec![Ai::new("../x")];
    assert!(p.validate().is_err());
    p.ais = vec![Ai::new("future-ai")];
    p.validate().unwrap();
}
/// A new version of WheelAI keeps the AIs, their order and their models, and never looks for more.
#[test]
fn an_update_keeps_the_ais() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("prefs");
    let mut p = Preferences::default();
    p.find_ais = false;
    p.ais = vec![Ai::new("groq"), Ai::new("codex")];
    p.ais[1].model = "gpt-6-luna".into();
    p.save(&file).unwrap();
    // As written by the versions before: nothing about looking for AIs.
    assert!(!std::fs::read_to_string(&file).unwrap().contains("find_ais"));
    let back = Preferences::load(&file).unwrap();
    assert_eq!((back.ais, back.find_ais), (p.ais, false));
}
/// Free options go first for everyone: files from when it was off, and left out, turn it on. Off
/// is written down from then on, so it stays off.
#[test]
fn free_options_go_first_until_switched_off() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("prefs");
    let mut p = Preferences::default();
    assert!(p.free_first);
    p.save(&file).unwrap();
    let old = std::fs::read_to_string(&file).unwrap();
    assert!(!old.contains("free_first"));
    assert!(Preferences::load(&file).unwrap().free_first);
    // As the versions before wrote it when it was on.
    let on = old.replacen('{', r#"{"free_first": true,"#, 1);
    std::fs::write(&file, on).unwrap();
    assert!(Preferences::load(&file).unwrap().free_first);
    p.free_first = false;
    for _ in 0..2 {
        p.save(&file).unwrap();
        p = Preferences::load(&file).unwrap();
        assert!(!p.free_first);
    }
}
#[test]
fn personality() {
    let mut p = Preferences::default();
    assert_eq!(p.personality, "Lively");
    // Lively is left out of the file, so older files load and are written unchanged.
    let json = serde_json::to_string(&p).unwrap();
    assert!(!json.contains("personality"));
    let back: Preferences = serde_json::from_str(&json).unwrap();
    assert_eq!(back.personality, "Lively");
    p.personality = "Calm".into();
    assert!(p.validate().is_ok());
    let json = serde_json::to_string(&p).unwrap();
    assert!(json.contains(r#""personality":"Calm""#));
    p.personality = "Wild".into();
    assert!(p.validate().is_err());
}
#[test]
fn the_bubbles_side() {
    let mut p = Preferences::default();
    assert_eq!(p.bubble, "Bottom");
    // The bottom is left out of the file, so older files load and are written unchanged.
    let json = serde_json::to_string(&p).unwrap();
    assert!(!json.contains("bubble"));
    let back: Preferences = serde_json::from_str(&json).unwrap();
    assert_eq!(back.bubble, "Bottom");
    for side in ["Bottom", "Top"] {
        p.bubble = side.into();
        assert!(p.validate().is_ok(), "{side}")
    }
    assert!(
        serde_json::to_string(&p)
            .unwrap()
            .contains(r#""bubble":"Top""#)
    );
    p.bubble = "Middle".into();
    assert!(p.validate().is_err());
    // A file from when it could go to the sides still loads, with the bubble at the bottom.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("preferences.json");
    for side in ["Left", "Right"] {
        p.bubble = side.into();
        std::fs::write(&file, serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(Preferences::load(&file).unwrap().bubble, "Bottom", "{side}")
    }
}
#[test]
fn edited_prompts() {
    let mut p = Preferences::default();
    // Nothing edited is left out of the file, so older files load and are written unchanged.
    assert!(!serde_json::to_string(&p).unwrap().contains("prompts"));
    assert_eq!(
        p.instruction("rephrase", "").unwrap(),
        default_prompt("rephrase").unwrap()
    );
    assert!(
        p.instruction("translate", "Tamil")
            .unwrap()
            .starts_with("Translate the text into Tamil.")
    );
    // Every default is one a person could type: tidy, within the limit, and Translate's keeps
    // one {language}.
    for (id, text) in DEFAULTS {
        assert_eq!(tidy_prompt(text), text, "{id}");
        check_prompt(id, text).unwrap();
        assert!(p.instruction(id, "Tamil").is_ok(), "{id}");
    }
    // A rewritten prompt runs instead of the default, tidied as it's kept.
    p.set_prompt("rephrase", "  Make it sound like me.\r\nKeep it short.  ")
        .unwrap();
    assert!(p.edited("rephrase"));
    assert_eq!(
        p.instruction("rephrase", "").unwrap(),
        "Make it sound like me.\nKeep it short."
    );
    p.validate().unwrap();
    let json = serde_json::to_string(&p).unwrap();
    assert!(json.contains("Make it sound like me."));
    assert_eq!(serde_json::from_str::<Preferences>(&json).unwrap(), p);
    // Setting the default again forgets the edit.
    p.set_prompt("rephrase", default_prompt("rephrase").unwrap())
        .unwrap();
    assert!(!p.edited("rephrase") && p.prompts.is_empty());
    // Translate keeps one {language}, which becomes the language.
    assert!(p.set_prompt("translate", "Translate this").is_err());
    assert!(p.set_prompt("translate", "{language} {language}").is_err());
    p.set_prompt("translate", "Translate into {language}, keeping slang.")
        .unwrap();
    assert_eq!(
        p.instruction("translate", "French").unwrap(),
        "Translate into French, keeping slang."
    );
    // Only built-in actions with a prompt; nothing empty, too long or with control characters.
    for id in ["custom", "wheel", "pause", "user-1", "nope"] {
        assert!(p.set_prompt(id, "Do it").is_err(), "{id}");
    }
    assert!(p.set_prompt("shorten", "   ").is_err());
    assert!(p.set_prompt("shorten", &"a".repeat(4001)).is_err());
    assert!(p.set_prompt("shorten", "Cut\u{7}it").is_err());
    p.set_prompt("shorten", "Cut it\tdown.").unwrap();
    // Saved actions keep their own instruction.
    p.saved.push(Saved {
        id: "user-1".into(),
        name: "Mine".into(),
        instruction: "Rhyme it.".into(),
        enabled: true,
        icon: String::new(),
    });
    assert_eq!(p.instruction("user-1", "").unwrap(), "Rhyme it.");
    p.validate().unwrap();
    // A file from a build that offers another action loads, keeping that prompt unused.
    p.prompts
        .insert("future-action".into(), "Do the new thing.".into());
    p.validate().unwrap();
    assert_eq!(p.prompt("future-action"), None);
    // Hand-edited files are checked like typed prompts.
    for (id, bad) in [
        ("rephrase", ""),
        ("rephrase", " padded "),
        ("translate", "No placeholder"),
        ("../x", "Fine"),
    ] {
        let mut q = p.clone();
        q.prompts.insert(id.into(), bad.into());
        assert!(q.validate().is_err(), "{id}: {bad:?}");
    }
    // Reset forgets them.
    assert!(Preferences::default().prompts.is_empty());
}

#[test]
fn an_app_source_keeps_only_a_plain_id_and_a_short_name() {
    let s = Source::new(" com.tinyspeck.slackmacgap ", "Slack\u{7}");
    assert_eq!(
        (s.id.as_str(), s.name.as_str()),
        ("com.tinyspeck.slackmacgap", "Slack")
    );
    assert_eq!(Source::new("ms-teams.exe", "").name, "ms-teams.exe");
    assert_eq!(Source::new("bad\nid", "App").id, "");
    assert_eq!(
        Source::new("x.exe", &"n".repeat(200)).name.chars().count(),
        80
    );
}
#[test]
fn the_wheel_holds_one_to_seven_distinct_actions() {
    let mut p = Preferences::default();
    assert_eq!(
        p.wheel,
        [
            "rephrase",
            "shorten",
            "grammar",
            "professional",
            "friendly",
            "expand",
            "translate"
        ]
    );
    p.validate().unwrap();
    // Full: nothing more goes on, and an action can't be there twice.
    assert!(p.add_to_wheel("expand").is_err());
    assert!(p.add_to_wheel("custom").is_err());
    p.remove_from_wheel("expand").unwrap();
    assert!(p.add_to_wheel("shorten").is_err());
    for id in ["wheel", "pause", "custom", "user-9"] {
        assert!(p.add_to_wheel(id).is_err(), "{id}");
    }
    p.add_to_wheel("expand").unwrap();
    assert_eq!(p.wheel.last().map(String::as_str), Some("expand"));
    // Moving keeps the others in order and clamps the place.
    p.move_on_wheel("expand", 0);
    assert_eq!(p.wheel[..2], ["expand", "rephrase"]);
    p.move_on_wheel("expand", 99);
    assert_eq!(p.wheel.last().map(String::as_str), Some("expand"));
    // Down to one, which stays.
    while p.wheel.len() > 1 {
        let id = p.wheel[0].clone();
        p.remove_from_wheel(&id).unwrap();
    }
    p.validate().unwrap();
    let last = p.wheel[0].clone();
    assert!(p.remove_from_wheel(&last).is_err());
    // A file can't hold none, eight, duplicates or actions this build doesn't offer.
    for wheel in [
        vec![],
        vec!["rephrase"; 2],
        vec!["custom"],
        vec!["wheel"],
        vec!["summary"],
    ] {
        let mut q = p.clone();
        q.wheel = wheel.iter().map(|s| s.to_string()).collect();
        assert!(q.validate().is_err(), "{wheel:?}");
    }
    // Eight distinct actions: every built-in and one of your own.
    let mut q = p.clone();
    q.saved.push(Saved {
        id: "user-1".into(),
        name: "Mine".into(),
        instruction: "Do it.".into(),
        enabled: true,
        icon: String::new(),
    });
    q.wheel = ACTIONS[2..].iter().map(|a| a.0.to_string()).collect();
    q.validate().unwrap();
    q.wheel.push("user-1".into());
    assert!(q.validate().is_err());
}
#[test]
fn a_saved_action_leaves_the_wheel_and_the_rest_close_up() {
    let mut p = Preferences::default();
    p.saved.push(Saved {
        id: "user-1".into(),
        name: "Mine".into(),
        instruction: "Rhyme it.".into(),
        enabled: true,
        icon: String::new(),
    });
    p.wheel = vec!["shorten".into(), "user-1".into(), "grammar".into()];
    p.unpin("user-1");
    assert_eq!(p.wheel, ["shorten", "grammar"]);
    // Rephrase comes back only when the last action leaves.
    p.wheel = vec!["user-1".into()];
    p.unpin("user-1");
    assert_eq!(p.wheel, ["rephrase"]);
}
#[test]
fn an_eight_action_wheel_and_custom_are_upgraded_on_load() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("preferences.json");
    let load = |wheel: &[&str], extra: Option<(&str, &str)>| {
        let mut json = serde_json::to_value(Preferences::default()).unwrap();
        json["wheel"] = serde_json::json!(wheel);
        if let Some((action, key)) = extra {
            json["bindings"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({"action": action, "key": key, "enabled": true}));
        }
        std::fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
        Preferences::load(&file)
    };
    // The old default ends in Custom: dropping it gives the new default, and its shortcut goes.
    let old: Vec<&str> = [
        "rephrase",
        "shorten",
        "grammar",
        "professional",
        "friendly",
        "expand",
        "translate",
        "custom",
    ]
    .into();
    let p = load(&old, Some(("custom", "ctrl+alt+c"))).unwrap();
    assert_eq!(p.wheel, Preferences::default().wheel);
    assert!(p.bindings.iter().all(|b| b.action != "custom"));
    assert_eq!(p.bindings.len(), 2);
    // Actions WheelAI no longer has come off wherever they are; the others keep their order.
    let mid = [
        "summary", "custom", "rephrase", "shorten", "grammar", "bullets", "simple", "prompt",
    ];
    assert_eq!(
        load(&mid, None).unwrap().wheel,
        ["rephrase", "shorten", "grammar"]
    );
    let p = load(&["translate", "assertive"], Some(("summary", "ctrl+alt+s"))).unwrap();
    assert_eq!(p.wheel, ["translate"]);
    assert!(p.bindings.iter().all(|b| b.action != "summary"));
    assert!(!p.actions().iter().any(|a| a.0 == "summary"));
    // A wheel of nothing but removed actions gets the default.
    assert_eq!(
        load(&["custom", "prompt"], None).unwrap().wheel,
        Preferences::default().wheel
    );
    // Eight that all remain: the eighth comes off.
    let default = Preferences::default().wheel;
    let mut eight: Vec<&str> = default.iter().map(String::as_str).collect();
    eight.insert(0, "translate");
    eight.pop();
    eight.push("translate");
    let p = load(&eight, None).unwrap();
    assert_eq!(p.wheel, eight[..7]);
    // Only an old file's eight are cut short; anything else is judged as it is.
    let nine = [&eight[..], &["rephrase"]].concat();
    assert!(load(&nine, None).is_err());
}

#[test]
fn a_picture_that_cannot_be_copied_is_never_written_over() {
    let (mut tx, r) = start();
    assert!(tx.rich().is_none() && tx.writable());
    drop(tx);
    let mut tx = Transaction::begin(Draft {
        revision: r.clone(),
        at: 0,
        text: "See \u{fffc} here".into(),
    })
    .unwrap();
    assert!(tx.rich().is_none() && !tx.writable());
    assert!(tx.apply(&"Look here".into(), 8).is_err());
    assert_eq!(r.get(), 0)
}

#[test]
fn a_message_may_open_with_heres_but_an_ai_remark_may_not() {
    let source = "this is where we are with the campaign";
    let check = |out: &str| validate_output(source, out, false);
    check("Here's a quick update on our campaign.").unwrap();
    assert!(check("Here's the rewritten text:\nWe are on track.").is_err());
    assert!(check("Sure, this is where we are.").is_err());
    // What someone wrote themself isn't a remark.
    validate_output("sure, heres the plan", "Sure, this is the plan.", false).unwrap();
}
#[test]
fn only_shorten_and_own_actions_may_leave_details_out() {
    for (id, _) in DEFAULTS {
        assert_eq!(condenses(id), id == "shorten", "{id}");
    }
    assert!(condenses("my-own"));
}

#[test]
fn a_number_range_may_be_written_another_way_but_not_changed() {
    let check = |a: &str, b: &str| validate_output(a, b, false).is_ok();
    for same in [
        "Closed 24\u{2013}26 Dec.",
        "Closed from 24 to 26 Dec.",
        "Closed 24-26 Dec.",
    ] {
        assert!(check("closed 24-26 Dec", same), "{same}");
    }
    assert!(!check("closed 24-26 Dec", "Closed 24-27 Dec."));
    assert!(!check("closed 24-26 Dec", "Closed from 24 Dec."));
    // Dates, scores and codes keep their form.
    assert!(!check("due 2026-12-23", "Due 23-12-2026"));
    assert!(!check("we won 4-3", "We won 3 to 4"));
}
/// A link to nowhere isn't a missing file: settings behind it may come back, so it's left alone.
#[cfg(unix)]
#[test]
fn a_broken_link_is_refused_and_kept() {
    let d = tempfile::tempdir().unwrap();
    let link = d.path().join("prefs");
    std::os::unix::fs::symlink(d.path().join("gone"), &link).unwrap();
    assert_eq!(read_capped(&link), Err(ReadError::Unsafe));
    assert!(Preferences::load(&link).is_err());
    assert!(link.is_symlink());
    assert_eq!(read_capped(&d.path().join("nothing")), Ok(None));
}
#[test]
fn files_that_asked_codex_to_hurry_still_open() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("preferences.json");
    let json = serde_json::to_string(&Preferences::default()).unwrap();
    std::fs::write(&file, json.replacen('{', r#"{"fast_codex": true,"#, 1)).unwrap();
    let p = Preferences::load(&file).unwrap();
    assert!(p == Preferences::default());
    p.save(&file).unwrap();
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("fast_codex")
    );
}
