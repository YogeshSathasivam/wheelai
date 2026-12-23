//! Usage counting: what's recorded, time saved, Undo, limits, and files from every version.
use std::{fs, path::Path};
use wheelai_core::*;

const DAY: &str = "2026-12-22";

fn run(action: &str, outcome: Outcome, start: Start, pick_ms: u64) -> Run<'_> {
    Run {
        action,
        outcome,
        start,
        words_in: 10,
        words_out: 8,
        pick_ms,
        done_ms: pick_ms + 3000,
        language: "",
        app: None,
        kind: None,
    }
}

#[test]
fn a_run_counts_on_its_day_and_in_the_total() {
    let mut s = Stats::new(DAY);
    s.record(DAY, &run("rephrase", Outcome::Replaced, Start::Wheel, 900));
    let mut t = run("translate", Outcome::Replaced, Start::Shortcut, 0);
    t.language = "Tamil";
    s.record(DAY, &t);
    s.record(
        "2026-12-01",
        &run("rephrase", Outcome::Failed, Start::Wheel, 0),
    );
    let week = s.span(DAY, Some(7));
    assert_eq!(week.results(), 2);
    assert_eq!(week.runs(), 2);
    assert_eq!((week.words_in, week.words_out), (20, 16));
    assert_eq!(week.languages["Tamil"], 1);
    assert_eq!((week.starts.wheel, week.starts.shortcut), (1, 1));
    assert_eq!(week.actions["rephrase"].done_ms, 3900);
    let all = s.span(DAY, None);
    assert_eq!(all.runs(), 3);
    assert_eq!(all, s.span(DAY, Some(30)));
    // A failed run counts no words, and only results count a language.
    let mut f = run("translate", Outcome::Refused, Start::Wheel, 0);
    f.language = "French";
    s.record(DAY, &f);
    assert!(!s.span(DAY, None).languages.contains_key("French"));
    assert_eq!(s.span(DAY, None).words_in, 20);
    // AIs.
    s.ai(
        DAY,
        "codex",
        Attempt::Answered {
            ms: 2000,
            stood_in: false,
        },
    );
    s.ai(
        DAY,
        "openrouter",
        Attempt::Answered {
            ms: 1000,
            stood_in: true,
        },
    );
    s.ai(DAY, "copilot", Attempt::Unavailable);
    s.ai(DAY, "codex", Attempt::Refused);
    let ais = s.span(DAY, Some(1)).ais;
    assert_eq!((ais["codex"].answered, ais["codex"].refused), (1, 1));
    assert_eq!(ais["openrouter"].stood_in, 1);
    assert_eq!(ais["copilot"].unavailable, 1);
    // Ids that aren't ids, and days that aren't days, are never recorded.
    s.record(DAY, &run("Not An Id", Outcome::Replaced, Start::Wheel, 0));
    s.record(
        "yesterday",
        &run("rephrase", Outcome::Replaced, Start::Wheel, 0),
    );
    s.ai(DAY, "../codex", Attempt::Unavailable);
    assert!(!s.total.actions.contains_key("Not An Id"));
    assert!(!s.total.ais.contains_key("../codex"));
    assert_eq!(s.total.actions["rephrase"].replaced, 1);
}

#[test]
fn time_saved_follows_the_old_way() {
    let mut s = Stats::new(DAY);
    // Five Quick Rephrases with no choosing, one wheel action chosen slowly.
    let mut kept = vec![];
    for _ in 0..5 {
        kept.push(s.record(DAY, &run("rephrase", Outcome::Replaced, Start::Shortcut, 0)));
    }
    s.record(
        DAY,
        &run("friendly", Outcome::Replaced, Start::Wheel, 15_000),
    );
    assert_eq!(s.total.saved_ms(30), 165_000);
    // Undo takes one back out.
    s.undone(DAY, "rephrase", kept[0].as_ref());
    assert_eq!(s.total.saved_ms(30), 135_000);
    assert_eq!(s.total.actions["rephrase"].undone, 1);
    // A different old way recalculates everything at once.
    assert_eq!(s.total.saved_ms(20), 85_000);
    // Nothing counts for practice, refusals, failures, cancels or "Already looks good".
    for o in [
        Outcome::NoChange,
        Outcome::Refused,
        Outcome::Failed,
        Outcome::Cancelled,
    ] {
        assert!(s.record(DAY, &run("shorten", o, Start::Wheel, 0)).is_none());
    }
    assert!(
        s.record(DAY, &run("shorten", Outcome::Replaced, Start::TryIt, 0))
            .is_none()
    );
    assert_eq!(s.total.saved_ms(30), 135_000);
    assert_eq!(s.total.actions["shorten"].replaced, 1);
    // A copied result still needs pasting; choosing is capped and never goes below zero.
    let mut c = Stats::new(DAY);
    c.record(DAY, &run("grammar", Outcome::Copied, Start::Wheel, 0));
    assert_eq!(c.total.saved_ms(30), 28_000);
    c.record(
        DAY,
        &run("grammar", Outcome::Replaced, Start::Wheel, 900_000),
    );
    assert_eq!(c.total.actions["grammar"].pick_ms, PICK_CAP_MS);
    let mut slow = Stats::new(DAY);
    slow.record(
        DAY,
        &run("grammar", Outcome::Replaced, Start::Wheel, 900_000),
    );
    assert_eq!(slow.total.saved_ms(30), 0);
}

#[test]
fn undo_after_midnight_takes_back_the_day_it_was_counted() {
    let mut s = Stats::new("2026-12-21");
    let k = s.record(
        "2026-12-21",
        &run("rephrase", Outcome::Replaced, Start::Wheel, 1000),
    );
    s.undone(DAY, "rephrase", k.as_ref());
    assert_eq!(s.days["2026-12-21"].actions["rephrase"].kept, 0);
    assert_eq!(s.days["2026-12-21"].actions["rephrase"].pick_ms, 0);
    assert_eq!(s.days[DAY].actions["rephrase"].undone, 1);
    assert_eq!(s.total.actions["rephrase"].kept, 0);
    assert_eq!(s.total.saved_ms(30), 0);
}

#[test]
fn old_days_are_pruned_and_caps_drop_quietly() {
    let mut s = Stats::new("2025-01-01");
    let start = day_number("2025-01-01").unwrap();
    for n in 0..450 {
        s.record(
            &day_key(start + n),
            &run("rephrase", Outcome::Replaced, Start::Wheel, 0),
        );
    }
    assert_eq!(s.days.len(), KEEP_DAYS as usize);
    assert_eq!(s.total.actions["rephrase"].replaced, 450);
    assert!(s.validate().is_ok());
    let mut many = Stats::new(DAY);
    for i in 0..140 {
        many.record(
            DAY,
            &run(&format!("user-{i}"), Outcome::Replaced, Start::Wheel, 0),
        );
    }
    assert_eq!(many.days[DAY].actions.len(), 128);
    assert!(many.validate().is_ok());
}

#[test]
fn streaks_end_after_a_missed_day() {
    let mut s = Stats::new("2026-12-01");
    for d in [
        "2026-12-10",
        "2026-12-11",
        "2026-12-12",
        "2026-12-13",
        "2026-12-20",
        "2026-12-21",
    ] {
        s.record(d, &run("rephrase", Outcome::Replaced, Start::Wheel, 0));
    }
    // A cancelled run isn't a day used.
    s.record(
        "2026-12-19",
        &run("rephrase", Outcome::Cancelled, Start::Wheel, 0),
    );
    assert_eq!(s.streak(DAY), (2, 4));
    assert_eq!(s.streak("2026-12-21"), (2, 4));
    assert_eq!(s.streak("2026-12-23"), (0, 4));
    assert_eq!(s.daily(DAY, 3), vec![1, 1, 0]);
    // But a run with no result is: "Already looks good", turned down, or no AI answering.
    for (d, outcome) in [
        ("2026-12-22", Outcome::NoChange),
        ("2026-12-19", Outcome::Failed),
        ("2026-12-18", Outcome::Refused),
    ] {
        s.record(d, &run("rephrase", outcome, Start::TryIt, 0));
    }
    assert_eq!(s.streak(DAY), (5, 5));
    assert_eq!(s.daily(DAY, 3), vec![1, 1, 1]);
    assert_eq!(s.span(DAY, Some(1)).results(), 0);
    // Across the end of a year.
    let mut y = Stats::new("2026-12-30");
    for d in ["2026-12-30", "2026-12-31", "2027-01-01"] {
        y.record(d, &run("rephrase", Outcome::Replaced, Start::Wheel, 0));
    }
    assert_eq!(y.streak("2027-01-01"), (3, 3));
}

#[test]
fn files_round_trip_and_a_bad_one_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("usage.json");
    // No file yet: a fresh start, and nothing written.
    assert_eq!(Stats::load(&path, DAY).unwrap(), Stats::new(DAY));
    assert!(!path.exists());
    // Nothing counted is a tiny file.
    Stats::new(DAY).save(&path).unwrap();
    assert!(fs::metadata(&path).unwrap().len() < 80);
    let mut s = Stats::new(DAY);
    s.record(DAY, &run("rephrase", Outcome::Replaced, Start::Wheel, 0));
    s.ai(
        DAY,
        "codex",
        Attempt::Answered {
            ms: 1,
            stood_in: false,
        },
    );
    s.save(&path).unwrap();
    assert_eq!(Stats::load(&path, DAY).unwrap(), s);
    // Damaged, invalid, a link, too big: refused and never rewritten.
    for bad in [
        "{not json".to_string(),
        r#"{"version":1,"since":"never"}"#.into(),
        r#"{"version":1,"since":"2026-12-22","total":{"actions":{"BAD":{}}}}"#.into(),
        r#"{"version":1,"since":"2026-12-22","extra":1}"#.into(),
        format!(
            r#"{{"version":1,"since":"2026-12-22","pad":"{}"}}"#,
            "x".repeat(1_100_000)
        ),
    ] {
        fs::write(&path, &bad).unwrap();
        assert_eq!(Stats::load(&path, DAY), Err(Unread::Damaged));
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
    // A newer WheelAI's file, even with fields this build doesn't know, is told apart.
    fs::write(&path, r#"{"version":2,"since":"2026-12-22","later":true}"#).unwrap();
    assert_eq!(Stats::load(&path, DAY), Err(Unread::Newer));
    #[cfg(unix)]
    {
        let target = dir.path().join("elsewhere.json");
        Stats::new(DAY).save(&target).unwrap();
        let link = dir.path().join("link.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(Stats::load(&link, DAY), Err(Unread::Damaged));
    }
}

/// The file the first release writes. Never edit it: every later build must still read it.
#[test]
fn the_first_format_still_loads() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/usage-v1.json");
    let s = Stats::load(&path, "2026-12-21").unwrap();
    assert_eq!(s.since, "2026-12-01");
    assert_eq!(s.total.results(), 12);
    assert_eq!(s.total.runs(), 14);
    assert_eq!(s.total.saved_ms(30), 309_700);
    assert_eq!(s.span("2026-12-21", Some(7)).results(), 6);
    assert_eq!(s.streak("2026-12-21"), (2, 2));
    // An action this build doesn't know is kept, not dropped.
    assert_eq!(s.total.actions["future-action"].failed, 1);
    assert_eq!(s.total.ais["openrouter"].stood_in, 1);
}

#[test]
fn usage_preferences_stay_out_of_the_file_until_changed() {
    let p = Preferences::default();
    assert!(p.keep_usage && p.count_apps);
    assert_eq!(p.old_way_s, OLD_WAY_S);
    let json = serde_json::to_string(&p).unwrap();
    assert!(!json.contains("keep_usage") && !json.contains("old_way_s"));
    assert!(!json.contains("count_apps"));
    let mut q = p.clone();
    q.keep_usage = false;
    q.count_apps = false;
    q.old_way_s = 45;
    let back: Preferences = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
    assert_eq!(back, q);
    for bad in [0, 4, 7, 125] {
        q.old_way_s = bad;
        assert!(q.validate().is_err(), "{bad}");
    }
}

#[test]
fn apps_and_kinds_count_kept_results_and_undo_takes_them_back() {
    let mut s = Stats::new(DAY);
    let slack = Source::new("com.tinyspeck.slackmacgap", "Slack");
    let mut r = run("rephrase", Outcome::Replaced, Start::Wheel, 0);
    r.app = Some(&slack);
    r.kind = Some(kind_of(&slack.id));
    let kept = s.record(DAY, &r);
    s.record(DAY, &r);
    // A failed run and Try it count for neither.
    let mut failed = r;
    failed.outcome = Outcome::Failed;
    s.record(DAY, &failed);
    let mut practice = r;
    practice.start = Start::TryIt;
    s.record(DAY, &practice);
    let day = s.span(DAY, Some(1));
    assert_eq!(day.kinds["messages"], 2);
    let a = &day.apps["com.tinyspeck.slackmacgap"];
    assert_eq!(
        (a.name.as_str(), a.kind.as_str(), a.results),
        ("Slack", "messages", 2)
    );
    assert_eq!(a.by["rephrase"], 2);
    // Undo after midnight takes it back on the day it was counted.
    s.undone("2026-12-23", "rephrase", kept.as_ref());
    let day = s.span(DAY, Some(1));
    assert_eq!(day.kinds["messages"], 1);
    assert_eq!(day.apps["com.tinyspeck.slackmacgap"].results, 1);
    assert_eq!(s.total.apps["com.tinyspeck.slackmacgap"].by["rephrase"], 1);
}

#[test]
fn apps_can_be_left_out_or_forgotten_and_kinds_stay() {
    let mut s = Stats::new(DAY);
    let chat = Source::new("com.openai.chat", "ChatGPT");
    // Count which apps off: the kind is still counted, the app isn't.
    let mut r = run("rephrase", Outcome::Copied, Start::Shortcut, 0);
    r.kind = Some(kind_of(&chat.id));
    s.record(DAY, &r);
    assert_eq!(s.total.kinds["prompts"], 1);
    assert!(!s.has_apps());
    r.app = Some(&chat);
    s.record(DAY, &r);
    assert!(s.has_apps());
    s.forget_apps();
    assert!(!s.has_apps());
    assert_eq!(s.span(DAY, Some(1)).kinds["prompts"], 2);
    // An app whose name couldn't be kept isn't counted by app.
    let odd = Source {
        id: "x.exe".into(),
        name: "bad\nname".into(),
    };
    r.app = Some(&odd);
    s.record(DAY, &r);
    assert!(!s.has_apps());
    assert!(s.validate().is_ok());
}

#[test]
fn counts_with_apps_save_and_load_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("usage.json");
    let mut s = Stats::new(DAY);
    for (id, name, action) in [
        ("com.tinyspeck.slackmacgap", "Slack", "rephrase"),
        (
            "com.apple.Safari.WebApp.EC662CFC-DD12-4B11-AFC9-85C7BDEAC488",
            "ChatGPT - Personal",
            "rephrase",
        ),
        ("com.example.unknown", "Some App", "shorten"),
    ] {
        let app = Source::new(id, name);
        let mut r = run(action, Outcome::Replaced, Start::Shortcut, 500);
        r.app = Some(&app);
        r.kind = Some(kind_of(&app.id));
        s.record(DAY, &r);
    }
    s.save(&path).unwrap();
    assert_eq!(Stats::load(&path, DAY).unwrap(), s);
}
/// Dozens of apps every day for over a year still save: old days forget their apps, nothing else.
#[test]
fn heavy_use_for_over_a_year_still_saves() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("usage.json");
    let last = day_number(DAY).unwrap();
    let mut s = Stats::new(&day_key(last - 399));
    let apps: Vec<_> = (0..40)
        .map(|n| Source::new(&format!("com.example.application-{n}"), "An app"))
        .collect();
    for day in last - 399..=last {
        for app in &apps {
            let mut r = run("rephrase", Outcome::Replaced, Start::Wheel, 500);
            r.app = Some(app);
            s.record(&day_key(day), &r);
        }
    }
    let (total, streak) = (s.total.clone(), s.streak(DAY));
    assert!(serde_json::to_vec(&s).unwrap().len() as u64 > FILE_MAX);
    s.save(&path).unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < FILE_MAX);
    let back = Stats::load(&path, DAY).unwrap();
    assert_eq!(back, s);
    // Totals, the streak, every day's actions and the last month's apps are all still there.
    assert_eq!((&back.total, back.streak(DAY)), (&total, streak));
    assert_eq!(back.days.len(), 400);
    assert!(back.days.values().all(|d| d.used() == 40));
    assert_eq!(back.span(DAY, Some(30)).apps.len(), 40);
    assert!(back.days.values().next().unwrap().apps.is_empty());
}
