//! History: what's kept, its limits, and files it must refuse.
use std::fs;
use wheelai_core::*;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;

fn write(h: &mut History, at: i64, text: &str) -> u64 {
    let edit = Edit::from(text);
    h.add(&Written {
        at,
        action: "rephrase",
        name: "Rephrase",
        app: None,
        edit: &edit,
        placed: true,
    })
}
fn texts(h: &History) -> Vec<&str> {
    h.items().iter().map(|i| i.text.as_str()).collect()
}

#[test]
fn results_are_kept_newest_first_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let mut h = History::load(&path).unwrap_or_else(|_| panic!("no file yet"));
    assert!(h.items().is_empty());
    write(&mut h, NOW, "first");
    let edit = Edit {
        text: "வணக்கம் 👋".into(),
        html: Some("<b>வணக்கம்</b> 👋".into()),
        read: Some("not kept".into()),
    };
    let app = Source::new("com.tinyspeck.slackmacgap", "Slack");
    h.add(&Written {
        at: NOW + 1,
        action: "user-1",
        name: "Say yes",
        app: Some(&app),
        edit: &edit,
        placed: false,
    });
    h.save(&path).unwrap();
    let back = History::load(&path).unwrap_or_else(|_| panic!("damaged"));
    assert!(back == h);
    assert_eq!(texts(&back), ["வணக்கம் 👋", "first"]);
    let i = &back.items()[0];
    assert_eq!(i.html.as_deref(), Some("<b>வணக்கம்</b> 👋"));
    assert_eq!((i.name.as_str(), i.app_name.as_str()), ("Say yes", "Slack"));
    assert!(!i.placed);
    assert!(!fs::read_to_string(&path).unwrap().contains("not kept"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "others can read it");
    }
}
#[test]
fn old_results_go_on_time() {
    let mut h = History::default();
    write(&mut h, NOW - 30 * DAY, "thirty days");
    write(&mut h, NOW - 30 * DAY + 1, "just under");
    write(&mut h, NOW - 2 * DAY, "two days");
    write(&mut h, NOW, "now");
    assert_eq!((h.older(NOW, 30), h.older(NOW, 1)), (1, 3));
    assert!(h.expire(NOW, 30));
    assert!(!h.expire(NOW, 30));
    assert_eq!(texts(&h), ["now", "two days", "just under"]);
    assert!(h.expire(NOW, 1));
    assert_eq!(texts(&h), ["now"]);
}
#[test]
fn the_oldest_go_when_there_are_too_many_or_too_much() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let mut h = History::default();
    for i in 0..HISTORY_MAX + 5 {
        write(&mut h, NOW, &i.to_string());
    }
    assert_eq!(h.items().len(), HISTORY_MAX);
    assert_eq!(h.items()[0].text, (HISTORY_MAX + 4).to_string());
    // The longest results there can be, in letters that take the most room.
    for _ in 0..HISTORY_MAX {
        write(&mut h, NOW, &"\"👋".repeat(5000));
    }
    assert!(h.items().len() > 10 && h.items().len() < HISTORY_MAX);
    h.save(&path).unwrap();
    assert!(fs::metadata(&path).unwrap().len() <= FILE_MAX);
    assert!(History::load(&path).is_ok());
}
#[test]
fn oversized_formatting_is_left_out_and_the_words_stay() {
    let mut h = History::default();
    let edit = Edit {
        text: "words".into(),
        html: Some("x".repeat(70_000)),
        read: None,
    };
    h.add(&Written {
        at: NOW,
        action: "shorten",
        name: "Shorten",
        app: None,
        edit: &edit,
        placed: true,
    });
    assert_eq!(texts(&h), ["words"]);
    assert!(h.items()[0].html.is_none());
}
#[test]
fn removing_one_leaves_the_rest_and_ids_are_never_reused() {
    let mut h = History::default();
    let a = write(&mut h, NOW, "a");
    let b = write(&mut h, NOW, "b");
    assert!(h.remove(b));
    assert!(!h.remove(b));
    assert_eq!(texts(&h), ["a"]);
    let c = write(&mut h, NOW, "c");
    assert!(c != a && c != b);
}
#[test]
fn a_file_that_cannot_be_used_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    for (data, why) in [
        ("not json", Unread::Damaged),
        (
            r#"{"version":1,"next":1,"items":[{"id":1}]}"#,
            Unread::Damaged,
        ),
        (r#"{"version":99,"later":true}"#, Unread::Newer),
    ] {
        fs::write(&path, data).unwrap();
        assert!(History::load(&path).err() == Some(why), "{data}");
        assert_eq!(fs::read_to_string(&path).unwrap(), data);
    }
    fs::write(&path, vec![b' '; FILE_MAX as usize + 1]).unwrap();
    assert!(History::load(&path).err() == Some(Unread::Damaged));
    #[cfg(unix)]
    {
        let link = dir.path().join("link.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(History::load(&link).err() == Some(Unread::Damaged));
    }
}
/// What the first release writes. The fixture is never edited: every build must load it.
#[test]
fn the_first_history_file_still_loads() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/history-v1.json");
    let h = History::load(&path).unwrap_or_else(|_| panic!("damaged"));
    assert_eq!(
        texts(&h),
        ["Could we talk tomorrow?", "Three things we agreed"]
    );
    assert!(h.items()[0].placed && !h.items()[1].placed);
    assert_eq!(
        h.items()[1].html.as_deref(),
        Some("<b>Three</b> things we agreed")
    );
}
#[test]
fn history_is_on_and_stays_out_of_old_settings_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("preferences.json");
    let mut p = Preferences::default();
    assert!(p.keep_history && p.history_note);
    assert_eq!(p.history_days, 30);
    p.save(&path).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("history"));
    assert!(Preferences::load(&path).unwrap() == p);
    (p.keep_history, p.history_days, p.history_note) = (false, 7, false);
    p.save(&path).unwrap();
    assert!(Preferences::load(&path).unwrap() == p);
    p.history_days = 8;
    assert!(p.validate().is_err());
}
