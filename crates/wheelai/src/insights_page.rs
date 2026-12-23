//! The Insights page: what WheelAI did, counted on this computer. Time saved, actions, words, the
//! streak, each action and AI, and how actions start, over 7 days, 30 days or all time.
use super::*;
use crate::mascot::{Mood, orbit};
use crate::ui::*;
use rune::{Align, Color, El, Tx, col, el, icon, row, text};
use wheelai_core::{Act, Day, OLD_WAY_S, Unread, day_key, day_number, month_of, weekday};

/// The periods the page shows, and how many days each covers.
pub const SPANS: [(&str, Option<i64>); 3] = [
    ("7 days", Some(7)),
    ("30 days", Some(30)),
    ("All time", None),
];
const FEWEST_WEEKS: i64 = 16;
const MOST_WEEKS: i64 = 53;
/// The page's width less the calendar's: the page's margins, the card's padding and the weekday
/// names.
const BESIDE: f32 = 64. + 28. + NAMES_W;
/// A calendar square and the room between squares.
const CELL: f32 = 13.;
const STEP: f32 = 17.;
/// Room for the weekday names beside the calendar.
const NAMES_W: f32 = 36.;
const BAR_W: f32 = 140.;
const CONFIRM: &str = "Click Clear again to confirm";
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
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

/// `width` is the page's own, margins included: the room beside the sidebar, up to `PAGE_MAX`.
pub fn page(s: &State, p: Paint, width: f32) -> Page {
    let today = tally::today();
    let t = &s.tally;
    let span = t.stats.span(&today, SPANS[s.insights_span].1);
    let mut page = Page::new().child(period(s, p));
    match t.unread {
        Some(Unread::Damaged) => page = page.child(group(p, "unread", "", [item(
            p,
            "Insights couldn't be read",
            "The file is damaged, so nothing is counted. Start over keeps it aside as usage.json.bad.",
            button(p, "Start over", |s: &mut State| s.start_usage_over()),
        )])),
        Some(Unread::Newer) => page = page.child(group(p, "unread", "", [item(
            p,
            "Insights were saved by a newer WheelAI",
            "They're left as they are, so nothing is counted here. Update WheelAI to see them.",
            el(),
        )])),
        None => {}
    }
    if t.stats.total.runs() == 0 {
        return page
            .child(empty(p))
            .child(time_saved(s, p))
            .child(keep(s, p));
    }
    page = page
        .child(summary(s, p, &span))
        .child(streak(s, p, &today, width));
    if span.runs() == 0 {
        page = page.child(group(
            p,
            "quiet",
            "",
            [item(
                p,
                format!("Nothing in the last {}", SPANS[s.insights_span].0),
                "Pick All time to see everything counted.",
                el(),
            )],
        ))
    } else {
        page = page
            .child(insights_apps::kinds(s, p, &span))
            .child(insights_apps::apps(s, p, &span))
            .child(actions(s, p, &span))
            .child(ais(s, p, &span))
            .child(starts(p, &span))
    }
    page.child(time_saved(s, p)).child(keep(s, p))
}
/// The period control, with when counting started.
fn period(s: &State, p: Paint) -> El {
    let since = day_number(&s.tally.stats.since).map_or(String::new(), |n| {
        let (_, m, d) = civil(n);
        format!("Counted since {d} {}", MONTHS[m as usize - 1])
    });
    line().child(note(p, since).grow(1.)).child(segmented(
        p,
        "period",
        &SPANS.map(|s| s.0),
        s.insights_span,
        |s: &mut State, v| s.insights_span = SPANS.iter().position(|x| x.0 == v).unwrap_or(1),
    ))
}
/// The day and month of a day number.
fn civil(n: i64) -> (i64, u32, u32) {
    let key = day_key(n);
    let num = |r: std::ops::Range<usize>| key[r].parse().unwrap_or(1);
    (num(0..4) as i64, num(5..7), num(8..10))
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
            .child(label(p, "Run an action and it shows up here."))
            .child(note(p, "Only counts are kept, on this computer."))],
    )
}

/// The four figures, then the average time and how many words that is.
fn summary(s: &State, p: Paint, d: &Day) -> El {
    let top = d
        .actions
        .iter()
        .max_by_key(|(id, a)| (a.results(), std::cmp::Reverse(id.as_str())))
        .filter(|(_, a)| a.results() > 0)
        .map_or("—".to_string(), |(id, _)| action_name(s, id));
    let figures = row()
        .px(14.)
        .py(14.)
        .gap(16.)
        .center_y()
        .child(tinted(
            p,
            saved_words(d.saved_ms(s.settings.old_way_s)),
            "saved",
            p.accent_text,
        ))
        .child(divider(p))
        .child(figure(p, commas(d.runs() as u64), "actions run"))
        .child(divider(p))
        .child(figure(p, commas(d.words_in), "words rewritten"))
        .child(divider(p))
        .child(figure(p, top, "used most"));
    let mut words = vec![];
    if let Some(ms) = d.average_ms() {
        words.push(format!(
            "From shortcut to done in {:.1} s on average.",
            ms as f32 / 1000.
        ))
    }
    if let Some(c) = comparison(d.words_in) {
        words.push(format!("You've rewritten {c}."))
    }
    let mut rows = vec![figures];
    if !words.is_empty() {
        rows.push(col().px(14.).py(10.).child(note(p, words.join(" "))))
    }
    group(p, "summary", "", rows)
}
fn figure(p: Paint, value: String, what: &str) -> El {
    tinted(p, value, what, p.t.text)
}
/// A figure whose value is drawn in `color`.
fn tinted(p: Paint, value: String, what: &str, color: Color) -> El {
    col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(text(value).font(HEADLINE).color(color).wrap())
        .child(text(what.to_string()).font(SMALL).color(p.t.text_secondary))
}

/// A day before `now`, as people say it: by weekday within the week, else by its date.
fn past_day(n: i64, now: i64) -> String {
    if now - n < 7 {
        return format!("on {}", DAYS[weekday(n) as usize]);
    }
    let (_, m, d) = civil(n);
    format!("on {d} {}", MONTHS[m as usize - 1])
}
/// The run of days in three figures, then a calendar as wide as the card, shaded by actions used,
/// with the busiest day and a key.
fn streak(s: &State, p: Paint, today: &str, width: f32) -> El {
    // As many weeks as fit at about STEP each; the columns then share the width exactly.
    let weeks_shown =
        (((width - BESIDE + STEP - CELL) / STEP).floor() as i64).clamp(FEWEST_WEEKS, MOST_WEEKS);
    let (current, best) = s.tally.stats.streak(today);
    let Some(now) = day_number(today) else {
        return el();
    };
    let first = now - weekday(now) as i64 - (weeks_shown - 1) * 7;
    let months_shown = (weeks_shown * 7 + 15) / 30;
    let daily = s.tally.stats.daily(today, now - first + 1);
    let most = daily.iter().copied().max().unwrap_or(0).max(1);
    let active = daily.iter().filter(|n| **n > 0).count() as u32;
    // Four steps against the busiest day: none, a few, some, many.
    let shade = |count: u32| {
        if count == 0 {
            p.unused()
        } else {
            let step = (count * 3).div_ceil(most).clamp(1, 3) as f32;
            p.accent.alpha(0.25 + 0.25 * step)
        }
    };
    let days = |n: u32| format!("{n} {}", plural(n, "day", "days"));
    let chip = el()
        .size(36., 36.)
        .radius(18.)
        .center()
        .fill(if current > 0 {
            p.warn.alpha(if p.dark { 0.2 } else { 0.16 })
        } else {
            p.t.control_track
        })
        .a11y_hidden()
        .child(icon(&FIRE, 18.).color(if current > 0 {
            p.warn
        } else {
            p.t.text_secondary
        }));
    let figures = row()
        .gap(16.)
        .center_y()
        .child(chip)
        .child(figure(p, days(current), "current streak"))
        .child(divider(p))
        .child(figure(p, days(best), "best streak"))
        .child(divider(p))
        .child(figure(
            p,
            days(active),
            &format!("active in {months_shown} months"),
        ));
    let ended = (current == 0).then(|| match daily.iter().rposition(|n| *n > 0) {
        Some(i) => format!(
            "Your streak ended {}. Run an action today to start again.",
            past_day(first + i as i64, now)
        ),
        None => "Run an action today to start a streak.".into(),
    });

    let mut months = row().h(14.).gap(STEP - CELL).grow(1.).a11y_hidden();
    let mut weeks = row().gap(STEP - CELL).grow(1.);
    for w in 0..weeks_shown {
        let start = first + w * 7;
        // A month is named where it starts; the first column only when the next month is
        // three weeks off, so the two names don't overlap.
        let starts = month_of(start) != month_of(start - 7);
        let first_named = w == 0 && (1..3).all(|k| month_of(start + 7 * k) == month_of(start));
        // Each name sits in its week's column and runs over the next ones.
        let mut month = el().grow(1.).flex_basis(0.).min_w(0.).h(14.);
        if starts || first_named {
            month = month.child(
                text(MONTHS[month_of(start) as usize - 1])
                    .font(SMALL)
                    .color(p.t.text_secondary)
                    .absolute(0., 0.),
            )
        }
        months = months.child(month);
        let mut col_days = col().gap(STEP - CELL).grow(1.).flex_basis(0.).min_w(0.);
        for d in 0..7 {
            let n = start + d;
            let count = daily.get((n - first) as usize).copied().unwrap_or(0);
            let mut cell = el().w_full().h(CELL).radius(3.);
            cell = if n > now {
                cell.fill(rune::Color::TRANSPARENT)
            } else {
                cell.fill(shade(count))
            };
            if n == now {
                cell = cell.border(1.5, p.t.text)
            }
            col_days = col_days.child(cell)
        }
        weeks = weeks.child(col_days)
    }
    // Monday, Wednesday and Friday, as calendars label them.
    let mut names = col().gap(STEP - CELL).a11y_hidden();
    for (d, day) in DAYS.iter().enumerate() {
        let name = if d % 2 == 0 && d < 6 { &day[..3] } else { "" };
        names = names.child(
            el().h(CELL)
                .center_y()
                .child(text(name).font(SMALL).color(p.t.text_secondary)),
        )
    }
    let (busiest, busy) = daily
        .iter()
        .enumerate()
        .max_by_key(|(i, n)| (**n, *i))
        .map_or((now, 0), |(i, n)| (first + i as i64, *n));
    let busiest_words = if busy > 0 {
        let (_, m, d) = civil(busiest);
        format!(
            "Busiest day: {} {d} {}, {busy} {}",
            DAYS[weekday(busiest) as usize],
            MONTHS[m as usize - 1],
            plural(busy, "action", "actions")
        )
    } else {
        "No actions yet".into()
    };
    let mut key = row()
        .gap(4.)
        .center_y()
        .a11y_hidden()
        .child(text("Less").font(SMALL).color(p.t.text_secondary).mr(4.));
    for c in [0, 1, most.div_ceil(2).max(2), most.max(3)] {
        key = key.child(el().size(CELL - 2., CELL - 2.).radius(3.).fill(shade(c)))
    }
    key = key.child(text("More").font(SMALL).color(p.t.text_secondary).ml(4.));
    let calendar = col()
        .gap(6.)
        .role("img")
        .label(format!(
            "Actions each day for the last {months_shown} months. {busiest_words}"
        ))
        .child(row().child(el().w(NAMES_W)).child(months))
        .child(row().child(names.w(NAMES_W)).child(weeks.a11y_hidden()));
    let mut top = col().px(14.).py(12.).gap(8.).child(figures);
    if let Some(e) = ended {
        top = top.child(note(p, e))
    }
    group(
        p,
        "streak",
        "Streak",
        [
            top,
            col().px(14.).py(12.).gap(10.).child(calendar).child(
                row()
                    .gap(12.)
                    .center_y()
                    .child(note(p, busiest_words).grow(1.).shrink())
                    .child(key),
            ),
        ],
    )
}
/// A thin upright line between figures.
fn divider(p: Paint) -> El {
    el().w(1.).h(28.).fill(p.t.separator).a11y_hidden()
}

/// Every action run in the period, most used first.
fn actions(s: &State, p: Paint, d: &Day) -> El {
    let own = own_icons(&s.settings);
    let old = s.settings.old_way_s;
    let mut acts: Vec<(&String, &Act)> = d.actions.iter().filter(|(_, a)| a.runs() > 0).collect();
    acts.sort_by(|a, b| b.1.runs().cmp(&a.1.runs()).then(a.0.cmp(b.0)));
    let most = acts.first().map_or(1, |a| a.1.runs());
    let rows = acts.into_iter().map(|(id, a)| {
        let mut said = vec![];
        if id == "translate" {
            let mut langs: Vec<_> = d.languages.iter().collect();
            langs.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            said.extend(langs.iter().take(3).map(|(l, n)| format!("{l} {n}")))
        }
        if a.undone > 0 {
            said.push(format!("Undone {}", times(a.undone)))
        }
        let saved = a.saved_ms(old);
        if saved >= 60_000 {
            said.push(format!("{} saved", saved_words(saved).to_lowercase()))
        }
        let trouble = a.failed + a.refused;
        if trouble > 0 {
            said.push(format!("Didn't finish {}", times(trouble)))
        }
        icon_item(
            p,
            action_icon(id, &own),
            action_name(s, id),
            &said.join(" · "),
            tally_bar(p, a.runs(), most),
        )
        .key(id.as_str())
    });
    group(p, "actions", "Your actions", rows)
}
/// Each AI that took part, most answers first.
fn ais(s: &State, p: Paint, d: &Day) -> El {
    let mut list: Vec<_> = d.ais.iter().collect();
    list.sort_by(|a, b| b.1.answered.cmp(&a.1.answered).then(a.0.cmp(b.0)));
    let most = list.first().map_or(1, |a| a.1.answered);
    let mut rows: Vec<El> = list
        .into_iter()
        .map(|(id, t)| {
            let kind = ai::Kind::from_id(id);
            let name = kind.map_or("Removed AI", |k| k.name());
            let mut said = vec![];
            if t.answered > 0 {
                said.push(format!(
                    "Answers in {:.1} s on average",
                    t.ms as f32 / t.answered as f32 / 1000.
                ))
            }
            if t.stood_in > 0 {
                said.push(format!("Stood in {}", times(t.stood_in)))
            }
            if t.unavailable > 0 {
                said.push(format!("Couldn't answer {}", times(t.unavailable)))
            }
            if t.refused > 0 {
                said.push(format!("Answer turned down {}", times(t.refused)))
            }
            // As wide as the chips on the lists above, so the names line up.
            let mark = match kind {
                Some(k) => crate::logos::logo(p, k, 20.),
                None => glyph(p, &SPARK, 15.),
            };
            let lead = el().size(28., 28.).center().a11y_hidden().child(mark);
            lead_item(
                p,
                lead,
                name,
                &said.join(" · "),
                tally_bar(p, t.answered, most),
            )
            .key(id.as_str())
        })
        .collect();
    let _ = s;
    rows.push(item(
        p,
        "Plans and limits",
        "How much of each plan is left is on the AI page.",
        button(p, "Open AI page", |s: &mut State| s.go(Tab::Ai)),
    ));
    group(p, "ais", "AIs", rows)
}
fn starts(p: Paint, d: &Day) -> El {
    let s = &d.starts;
    let all = [
        ("wheel", s.wheel),
        ("your shortcuts", s.shortcut),
        ("floating button", s.floating),
        ("Try it", s.try_it),
    ];
    let total: u32 = all.iter().map(|a| a.1).sum::<u32>().max(1);
    let mut figures = row().px(14.).py(14.).gap(16.).center_y();
    for (i, (what, n)) in all.into_iter().enumerate() {
        if i > 0 {
            figures = figures.child(divider(p))
        }
        let share = (n as f32 * 100. / total as f32).round() as u32;
        let value = if n == 0 {
            "0".into()
        } else {
            format!("{} · {share}%", commas(n as u64))
        };
        figures = figures.child(figure(p, value, what))
    }
    group(p, "starts", "How you start actions", [figures])
}

/// The old way's length, which time saved is worked out from.
fn time_saved(s: &State, p: Paint) -> El {
    let old = s.settings.old_way_s;
    group(p, "time", "Time saved", [item(
        p,
        "Your old way took about",
        "Copying text into an AI chat, asking, and pasting the answer back. Each result you keep counts that, minus the time you spent choosing. The AI's wait, undone results, failures and Try it count nothing.",
        stepper(
            p,
            format!("{old} s"),
            |s: &mut State| s.change(|p| p.old_way_s = p.old_way_s.saturating_sub(5).max(5)),
            |s: &mut State| s.change(|p| p.old_way_s = (p.old_way_s + 5).min(120)),
        ),
    )])
    .key(if old == OLD_WAY_S { "time" } else { "time-own" })
}
/// The switch, and Clear.
fn keep(s: &State, p: Paint) -> El {
    let on = s.settings.keep_usage;
    let mut rows = vec![item(
        p,
        "Keep insights on this computer",
        if on {
            "Counts only. Insights never keeps your text, the AI's answers or what you type."
        } else {
            "Off: nothing new is counted. What's here stays until you clear it."
        },
        switch(p, "Keep insights", on, move |s: &mut State| {
            s.change(|p| p.keep_usage = !on)
        }),
    )];
    rows.extend(insights_apps::count_apps(s, p));
    rows.push(item(
        p,
        "Clear insights",
        "Starts counting again from today.",
        danger(p, "Clear…", |s: &mut State, _: &mut Tx| {
            if s.status == CONFIRM {
                s.status = s.clear_usage().err().unwrap_or("Insights cleared").into()
            } else {
                s.status = CONFIRM.into()
            }
        }),
    ));
    group(p, "keep", "", rows)
}

/// A count with its bar, as long as its share of the top count.
pub(crate) fn tally_bar(p: Paint, n: u32, most: u32) -> El {
    let share = n as f32 / most.max(1) as f32;
    let fill = if n == 0 { 0. } else { (BAR_W * share).max(4.) };
    row()
        .gap(10.)
        .center_y()
        .child(
            el().w(BAR_W)
                .h(6.)
                .radius(3.)
                .fill(p.t.control_track)
                .border(if p.solid { 1. } else { 0. }, p.t.separator)
                .a11y_hidden()
                .child(
                    el().key("fill")
                        .w(fill)
                        .h(6.)
                        .radius(3.)
                        .fill(p.accent)
                        .motion(GLIDE),
                ),
        )
        .child(
            text(commas(n as u64))
                .font(LABEL)
                .color(p.t.text)
                .min_w(36.)
                .align(Align::End),
        )
}
pub(crate) fn action_name(s: &State, id: &str) -> String {
    let name = s.settings.name(id);
    if name.is_empty() {
        "Removed action".into()
    } else {
        name
    }
}
fn plural(n: u32, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}
fn times(n: u32) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}
/// A number with thousands separated: 3,410.
pub fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    out
}
/// Time saved in plain words, always an estimate and never rounded up.
pub fn saved_words(ms: u64) -> String {
    let min = ms / 60_000;
    match min {
        0 => "Less than a minute".into(),
        1..60 => format!("About {min} min"),
        60..600 if min.is_multiple_of(60) => format!("About {} h", min / 60),
        60..600 => format!("About {} h {} min", min / 60, min % 60),
        _ => format!("About {} hours", min / 60),
    }
}
/// A light comparison for words rewritten, from fixed thresholds.
pub fn comparison(words: u64) -> Option<String> {
    Some(match words {
        0..500 => return None,
        500..7_500 => format!("about {} pages", words / 250),
        7_500..17_500 => "as much as a short story".into(),
        17_500..40_000 => "as much as a novelette".into(),
        40_000..80_000 => "as much as a novella".into(),
        _ => "as much as a novel".into(),
    })
}

/// A month of sample use, so the page can be previewed: `wheelai --snap … --scene insights`.
#[cfg(debug_assertions)]
pub fn preview(s: &mut State) {
    use wheelai_core::{Attempt, Outcome, Run, Source, Start, Stats, kind_of};
    let apps = [
        ("com.tinyspeck.slackmacgap", "Slack"),
        ("com.apple.mail", "Mail"),
        ("com.openai.codex", "ChatGPT"),
        ("com.apple.Notes", "Notes"),
        ("com.google.Chrome", "Google Chrome"),
        ("com.microsoft.VSCode", "Visual Studio Code"),
        ("com.microsoft.Word", "Microsoft Word"),
        ("com.microsoft.teams2", "Microsoft Teams"),
        ("com.figma.Desktop", "Figma"),
    ]
    .map(|(id, name)| Source::new(id, name));
    let today = tally::today();
    let now = day_number(&today).unwrap_or(0);
    let mut st = Stats::new(&day_key(now - 70));
    let acts = [
        "rephrase",
        "grammar",
        "shorten",
        "friendly",
        "translate",
        "professional",
    ];
    for back in 0..70i64 {
        // Every day but a few, busier midweek, with today's streak five days long.
        if back == 5 || back % 11 == 7 {
            continue;
        }
        let day = day_key(now - back);
        let n = 1 + ((back * 7 + 3) % 9) as usize;
        for i in 0..n {
            let id = acts[(i * i + back as usize) % acts.len()];
            let outcome = if i % 13 == 12 {
                Outcome::Copied
            } else {
                Outcome::Replaced
            };
            let start = [Start::Wheel, Start::Shortcut, Start::Wheel, Start::Floating][i % 4];
            st.record(
                &day,
                &Run {
                    action: id,
                    outcome,
                    start,
                    words_in: 20 + (i as u32 * 7) % 60,
                    words_out: 18 + (i as u32 * 5) % 50,
                    pick_ms: 600 + (i as u64 * 900) % 6000,
                    done_ms: 3200 + (i as u64 * 700) % 4000,
                    language: if id == "translate" {
                        ["Tamil", "French"][i % 2]
                    } else {
                        ""
                    },
                    app: Some(&apps[(i * 5 + back as usize) % apps.len()]),
                    kind: Some(kind_of(&apps[(i * 5 + back as usize) % apps.len()].id)),
                },
            );
            let by = if i % 9 == 8 { "openrouter" } else { "codex" };
            st.ai(
                &day,
                by,
                Attempt::Answered {
                    ms: 2400 + (i as u64 * 300) % 2000,
                    stood_in: by != "codex",
                },
            );
            if i % 9 == 8 {
                st.ai(&day, "codex", Attempt::Unavailable)
            }
        }
        if back % 6 == 0 {
            st.record(
                &day,
                &Run {
                    action: "rephrase",
                    outcome: Outcome::Replaced,
                    start: Start::TryIt,
                    words_in: 20,
                    words_out: 18,
                    pick_ms: 0,
                    done_ms: 2900,
                    language: "",
                    app: None,
                    kind: None,
                },
            );
        }
    }
    s.tally.stats = st;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_old_streak_is_dated_not_just_named_by_weekday() {
        let now = day_number("2026-12-23").unwrap();
        let ended = |day: &str| past_day(day_number(day).unwrap(), now);
        assert_eq!(ended("2026-12-21"), "on Monday");
        assert_eq!(ended("2026-12-17"), "on Thursday");
        assert_eq!(ended("2026-12-16"), "on 16 Dec");
        assert_eq!(ended("2026-09-02"), "on 2 Sep");
    }
}
