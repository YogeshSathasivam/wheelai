//! The Insights page's Streak: the days in a row with an action, and a calendar of them all.
use super::*;
use crate::insights_page::{civil, divider, figure, plural};
use crate::ui::*;
use rune::{El, col, el, icon, row, text};
use wheelai_core::{DAYS, day_name, day_number, month_of, month_short, weekday};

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

/// A day before `now`, as people say it: by weekday within the week, else by its date.
fn past_day(n: i64, now: i64) -> String {
    if now - n < 7 {
        return format!("on {}", day_name(n));
    }
    let (_, m, d) = civil(n);
    format!("on {d} {}", month_short(m))
}
/// The days the streak's calendar shows, by day number, and how many actions each had.
struct Days {
    now: i64,
    first: i64,
    weeks: i64,
    counts: Vec<u32>,
    most: u32,
}
impl Days {
    /// How strongly a day is coloured, in four steps against the busiest: none, a few, some, many.
    fn shade(&self, p: Paint, count: u32) -> rune::Color {
        if count == 0 {
            p.unused()
        } else {
            let step = (count * 3).div_ceil(self.most).clamp(1, 3) as f32;
            p.accent.alpha(0.25 + 0.25 * step)
        }
    }
    fn months(&self) -> i64 {
        (self.weeks * 7 + 15) / 30
    }
    /// The day with the most actions, the latest of equals.
    fn busiest(&self) -> String {
        let (day, busy) = self
            .counts
            .iter()
            .enumerate()
            .max_by_key(|(i, n)| (**n, *i))
            .map_or((self.now, 0), |(i, n)| (self.first + i as i64, *n));
        if busy == 0 {
            return "No actions yet".into();
        }
        let (_, m, d) = civil(day);
        format!(
            "Busiest day: {} {d} {}, {busy} {}",
            day_name(day),
            month_short(m),
            plural(busy, "action", "actions")
        )
    }
    /// How to start again, once the streak is over.
    fn ended(&self) -> String {
        match self.counts.iter().rposition(|n| *n > 0) {
            Some(i) => format!(
                "Your streak ended {}. Run an action today to start again.",
                past_day(self.first + i as i64, self.now)
            ),
            None => "Run an action today to start a streak.".into(),
        }
    }
}
/// The run of days in three figures, then a calendar as wide as the card, shaded by actions used,
/// with the busiest day and a key.
pub fn card(s: &State, p: Paint, today: &str, width: f32) -> El {
    // As many weeks as fit at about STEP each; the columns then share the width exactly.
    let weeks =
        (((width - BESIDE + STEP - CELL) / STEP).floor() as i64).clamp(FEWEST_WEEKS, MOST_WEEKS);
    let (current, best) = s.tally.stats.streak(today);
    let Some(now) = day_number(today) else {
        return el();
    };
    let first = now - weekday(now) as i64 - (weeks - 1) * 7;
    let counts = s.tally.stats.daily(today, now - first + 1);
    let days = Days {
        now,
        first,
        weeks,
        most: counts.iter().copied().max().unwrap_or(0).max(1),
        counts,
    };
    let mut top = col()
        .px(14.)
        .py(12.)
        .gap(8.)
        .child(figures(p, &days, current, best));
    if current == 0 {
        top = top.child(note(p, days.ended()))
    }
    let busiest = days.busiest();
    group(
        p,
        "streak",
        "Streak",
        [
            top,
            col()
                .px(14.)
                .py(12.)
                .gap(10.)
                .child(calendar(p, &days, &busiest))
                .child(
                    row()
                        .gap(12.)
                        .center_y()
                        .child(note(p, busiest).grow(1.).shrink())
                        .child(shades(p, &days)),
                ),
        ],
    )
}
/// The streak now, the best one and how many days had an action.
fn figures(p: Paint, days: &Days, current: u32, best: u32) -> El {
    let active = days.counts.iter().filter(|n| **n > 0).count() as u32;
    let said = |n: u32| format!("{n} {}", plural(n, "day", "days"));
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
    row()
        .gap(16.)
        .center_y()
        .child(chip)
        .child(figure(p, said(current), "current streak"))
        .child(divider(p))
        .child(figure(p, said(best), "best streak"))
        .child(divider(p))
        .child(figure(
            p,
            said(active),
            &format!("active in {} months", days.months()),
        ))
}
/// A column a week, a square a day, under the months' names.
fn calendar(p: Paint, days: &Days, busiest: &str) -> El {
    let mut months = row().h(14.).gap(STEP - CELL).grow(1.).a11y_hidden();
    let mut weeks = row().gap(STEP - CELL).grow(1.);
    for w in 0..days.weeks {
        let start = days.first + w * 7;
        // A month is named where it starts; the first column only when the next month is
        // three weeks off, so the two names don't overlap.
        let starts = month_of(start) != month_of(start - 7);
        let first_named = w == 0 && (1..3).all(|k| month_of(start + 7 * k) == month_of(start));
        // Each name sits in its week's column and runs over the next ones.
        let mut month = el().grow(1.).flex_basis(0.).min_w(0.).h(14.);
        if starts || first_named {
            month = month.child(
                text(month_short(month_of(start)))
                    .font(SMALL)
                    .color(p.t.text_secondary)
                    .absolute(0., 0.),
            )
        }
        months = months.child(month);
        let mut col_days = col().gap(STEP - CELL).grow(1.).flex_basis(0.).min_w(0.);
        for d in 0..7 {
            let n = start + d;
            let count = days
                .counts
                .get((n - days.first) as usize)
                .copied()
                .unwrap_or(0);
            let mut cell = el().w_full().h(CELL).radius(3.);
            cell = if n > days.now {
                cell.fill(rune::Color::TRANSPARENT)
            } else {
                cell.fill(days.shade(p, count))
            };
            if n == days.now {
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
    col()
        .gap(6.)
        .role("img")
        .label(format!(
            "Actions each day for the last {} months. {busiest}",
            days.months()
        ))
        .child(row().child(el().w(NAMES_W)).child(months))
        .child(row().child(names.w(NAMES_W)).child(weeks.a11y_hidden()))
}
/// What the calendar's shades mean, from less to more.
fn shades(p: Paint, days: &Days) -> El {
    let mut key = row()
        .gap(4.)
        .center_y()
        .a11y_hidden()
        .child(text("Less").font(SMALL).color(p.t.text_secondary).mr(4.));
    for c in [0, 1, days.most.div_ceil(2).max(2), days.most.max(3)] {
        key = key.child(
            el().size(CELL - 2., CELL - 2.)
                .radius(3.)
                .fill(days.shade(p, c)),
        )
    }
    key.child(text("More").font(SMALL).color(p.t.text_secondary).ml(4.))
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
