//! The History page: results WheelAI wrote, to copy again, with search, Delete, the switch and how
//! long they're kept. Anything that deletes more than one result warns first.
use super::*;
use crate::action_form::scrim;
use crate::history::{Ask, PAGE, now};
use crate::mascot::{Mood, orbit};
use crate::ui::*;
use rune::{Color, El, HourCycle, LocalTime, Tx, col, el, row, text};
use wheelai_core::{HISTORY_DAYS, Item, Unread, date_key, day_number, weekday};

const KEEP: [&str; 3] = ["1 day", "7 days", "30 days"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// "30 days", as a sentence says it.
pub fn days(n: u64) -> &'static str {
    HISTORY_DAYS
        .iter()
        .position(|d| *d == n)
        .map_or("30 days", |i| KEEP[i])
}
pub fn page(s: &State, p: Paint, clock: HourCycle) -> Page {
    let mut page = Page::new();
    if !s.settings.keep_history {
        return page.child(off(p));
    }
    if let Some(row) = trouble(s, p) {
        page = page.child(group(p, "trouble", "", [row]))
    }
    let items = s.history.kept.items();
    if items.is_empty() {
        if s.keeping() {
            page = page.child(empty(p))
        }
        return page.child(keep(s, p));
    }
    page = page.child(search(
        p,
        "history-search",
        &s.history.search,
        "Search history",
        |s| &mut s.history.search,
    ));
    let query = s.history.search.text.trim().to_lowercase();
    let found: Vec<&Item> = items.iter().filter(|i| matches(i, &query)).collect();
    if found.is_empty() {
        let words = format!(
            "Nothing in your history matches “{}”.",
            s.history.search.text.trim()
        );
        page = page.child(group(p, "none", "", [item(p, words, "", el())]))
    }
    let today = LocalTime::at(now());
    let mut list = col().key("results").gap(18.);
    for (name, items) in by_day(&found[..found.len().min(s.history.shown)], &today) {
        list = list.child(group(
            p,
            &name,
            &name,
            items.into_iter().map(|i| result(s, p, i, clock)),
        ))
    }
    if found.len() > s.history.shown {
        list = list.child(row().child(button(p, "Show more", |s: &mut State| {
            s.history.shown += PAGE
        })))
    }
    page.child(list).child(keep(s, p))
}
/// Whether a result's words, action or app hold `query`, which is in lower case.
fn matches(i: &Item, query: &str) -> bool {
    query.is_empty()
        || [&i.text, &i.name, &i.app_name]
            .iter()
            .any(|v| v.to_lowercase().contains(query))
}
/// Results under the day they were written on, newest first.
fn by_day<'a>(items: &[&'a Item], today: &LocalTime) -> Vec<(String, Vec<&'a Item>)> {
    let mut days: Vec<(String, Vec<&Item>)> = vec![];
    for i in items {
        let name = day(&LocalTime::at(i.at), today);
        match days.last_mut() {
            Some((d, list)) if *d == name => list.push(i),
            _ => days.push((name, vec![i])),
        }
    }
    days
}
/// Today, Yesterday or the date.
fn day(t: &LocalTime, today: &LocalTime) -> String {
    let number = |t: &LocalTime| date_key(t.year, t.month, t.day).and_then(|k| day_number(&k));
    let (Some(n), Some(now)) = (number(t), number(today)) else {
        return "Earlier".into();
    };
    match now - n {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => format!(
            "{} {} {}",
            DAYS[weekday(n) as usize % 7],
            t.day,
            MONTHS[(t.month as usize - 1) % 12]
        ),
    }
}
/// The time as this computer's clock shows it.
fn time(t: &LocalTime, clock: HourCycle) -> String {
    if clock.is_24_hour() {
        return format!("{:02}:{:02}", t.hour, t.minute);
    }
    let half = if t.hour < 12 { "AM" } else { "PM" };
    format!("{}:{:02} {half}", (t.hour + 11) % 12 + 1, t.minute)
}
/// A result: its first two lines, or all of it once clicked, then where it came from.
fn result(s: &State, p: Paint, i: &Item, clock: HourCycle) -> El {
    let (id, open) = (i.id, s.history.open == Some(i.id));
    let mut from = vec![i.name.clone()];
    if !i.app_name.is_empty() {
        from.push(i.app_name.clone())
    }
    from.push(time(&LocalTime::at(i.at), clock));
    if !i.placed {
        from.push("Not placed".into())
    }
    let from = from.join(" · ");
    let shown = text(i.text.clone())
        .font(BODY.lh(19.))
        .color(p.t.text)
        .wrap();
    let shown = if open { shown } else { shown.max_lines(2) };
    let words = col()
        .key("words")
        .role("button")
        .label(format!("{from}. {}", i.text))
        .focusable(true)
        .radius(6.)
        .focus_border(p.accent)
        .border(1., Color::TRANSPARENT)
        .gap(3.)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .on_press(move |s: &mut State| s.history.open = (!open).then_some(id))
        .child(shown.a11y_hidden())
        .child(note(p, from).a11y_hidden());
    let copy = if s.history.copied(id) {
        "Copied"
    } else {
        "Copy"
    };
    row()
        .key(format!("result-{id}"))
        .px(14.)
        .py(10.)
        .gap(12.)
        .transition(rise())
        .child(chip(p, action_icon(&i.action, &own_icons(&s.settings))))
        .child(words)
        .child(
            button(p, copy, move |s: &mut State, tx: &mut Tx| {
                s.copy_result(id, tx)
            })
            .key("copy")
            .min_w(64.),
        )
        .child(tool(p, &TRASH, "Delete", move |s: &mut State| {
            s.status.clear();
            s.forget_result(id)
        }))
}
fn empty(p: Paint) -> El {
    group(
        p,
        "empty",
        "",
        [col()
            .py(20.)
            .gap(10.)
            .center()
            .child(orbit(56., Mood::Idle).el().a11y_hidden())
            .child(label(p, "Results you get from now on show up here."))
            .child(note(p, "They stay on this computer."))],
    )
}
fn off(p: Paint) -> El {
    group(
        p,
        "off",
        "",
        [item(
            p,
            "History is off. Nothing is stored.",
            "Turn it on to copy results later. They stay on this computer.",
            primary(p, "Turn on history", State::switch_history),
        )],
    )
}
/// Why results aren't being kept, if they aren't.
fn trouble(s: &State, p: Paint) -> Option<El> {
    Some(match s.history.unread {
        Some(Unread::Damaged) => item(
            p,
            "History couldn't be read",
            "The file is damaged, so nothing is being kept. Starting over deletes it.",
            button(p, "Start over…", |s: &mut State| s.ask(Ask::Clear)),
        ),
        Some(Unread::Newer) => item(
            p,
            "History was saved by a newer WheelAI",
            "It's left as it is, so nothing is being kept here. Update WheelAI to see it.",
            el(),
        ),
        None if !s.keeping() => item(
            p,
            "Nothing is being kept",
            "Your settings couldn't be read, so WheelAI doesn't know if you want history.",
            el(),
        ),
        None if s.history.failed => item(
            p,
            "The latest changes aren't saved yet",
            "WheelAI couldn't write to its history file and will keep trying.",
            el(),
        ),
        None => return None,
    })
}
/// The switch, how long results are kept, and Clear.
fn keep(s: &State, p: Paint) -> El {
    let at = HISTORY_DAYS
        .iter()
        .position(|d| *d == s.settings.history_days)
        .unwrap_or(2);
    let mut rows = vec![
        item(
            p,
            "Keep history on this computer",
            "Only the results WheelAI writes, never the text you selected. Turning this off deletes them.",
            switch(p, "Keep history", true, State::switch_history),
        ),
        item(
            p,
            "Keep for",
            "Up to 200 results. Older ones are deleted.",
            segmented(p, "history-days", &KEEP, at, |s: &mut State, v| {
                let i = KEEP.iter().position(|k| *k == v).unwrap_or(2);
                s.choose_days(HISTORY_DAYS[i])
            }),
        ),
    ];
    if !s.history.kept.items().is_empty() {
        rows.push(item(
            p,
            "Clear history",
            "Deletes every result and keeps history on.",
            danger(p, "Clear…", |s: &mut State| s.ask(Ask::Clear)),
        ))
    }
    group(p, "keep", "Your history", rows)
}
/// Home's note, once, that results are kept.
pub fn news(s: &State, p: Paint) -> Option<El> {
    let new = s.settings.history_note && s.keeping();
    let kept = format!(
        "On this computer only, for {}. Copy one again, or turn this off, on the History page.",
        days(s.settings.history_days)
    );
    new.then(|| {
        group(
            p,
            "history-news",
            "",
            [item(
                p,
                "WheelAI now keeps your results",
                &kept,
                line()
                    .child(button(p, "Got it", State::history_seen))
                    .child(primary(p, "Open History", |s: &mut State| {
                        s.go(Tab::History)
                    })),
            )],
        )
    })
}
/// "all 24 saved results", or what to call one, or ones that can't be read.
fn count(n: usize) -> String {
    match n {
        0 => "everything saved in History".into(),
        1 => "the 1 saved result".into(),
        n => format!("all {n} saved results"),
    }
}
/// The warning before anything is deleted, over the dimmed page. Cancel has the keyboard, so
/// Return never deletes.
pub fn warning(s: &State, p: Paint) -> Option<El> {
    let ask = s.history.ask?;
    let all = s.history.kept.items().len();
    let (title, what, yes) = match ask {
        Ask::TurnOff => ("Turn off history?", count(all), "Turn off and delete"),
        Ask::Clear => ("Clear history?", count(all), "Delete"),
        Ask::Days(d) => {
            let n = s.history.kept.older(now(), d);
            let what = format!(
                "{n} {} older than {}",
                if n == 1 { "result" } else { "results" },
                days(d)
            );
            ("Keep results for less time?", what, "Delete older results")
        }
        Ask::Reset => (
            "Reset all settings?",
            "your shortcuts, actions, preferences, saved AI keys, insights and history".into(),
            "Reset everything",
        ),
    };
    let words = format!("This deletes {what} from this computer. You can't get them back.");
    let mut sheet = col()
        .key("warning")
        .role("alertdialog")
        .label(format!("{title} {words}"))
        .modal(true, State::dismiss)
        .w(420.)
        .padding(20.)
        .gap(12.)
        .radius(14.)
        .fill(p.t.bg)
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
        .transition(pop())
        .child(text(title).font(HEADLINE).color(p.t.text))
        .child(label(p, words).wrap());
    if let Some(e) = s.history.error {
        sheet = sheet.child(text(e).font(SMALL).color(p.danger).role("alert").label(e))
    }
    let buttons = row()
        .mt(4.)
        .gap(8.)
        .center_y()
        .child(el().grow(1.))
        .child(
            button(p, "Cancel", State::dismiss)
                .key("cancel")
                .autofocus(),
        )
        .child(danger(p, yes, move |s: &mut State| s.answer(ask)));
    Some(scrim(p, sheet.child(buttons)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_and_times_read_plainly() {
        // Wednesday 23 December 2026, 14:05 UTC.
        let now = 1_798_034_700_000;
        let at = |ms| LocalTime::at_offset(ms, 0);
        let hour = 3_600_000;
        assert_eq!(day(&at(now), &at(now)), "Today");
        assert_eq!(day(&at(now - 15 * hour), &at(now)), "Yesterday");
        assert_eq!(day(&at(now - 48 * hour), &at(now)), "Monday 21 December");
        assert_eq!(time(&at(now), HourCycle::H12), "2:05 PM");
        assert_eq!(time(&at(now), HourCycle::H24), "14:05");
        assert_eq!(time(&at(now - 14 * hour), HourCycle::H12), "12:05 AM");
        assert_eq!(time(&at(now - 2 * hour), HourCycle::H12), "12:05 PM");
        assert_eq!((days(1), days(30)), ("1 day", "30 days"));
        assert_eq!(
            (count(1), count(24)),
            ("the 1 saved result".into(), "all 24 saved results".into())
        );
    }
}
