//! The Insights page's apps and kinds of text: What you rewrite, one bar split by kind with a row
//! for each, and Where you use it, the apps results went to with their own icons. The kind comes
//! from the app (`wheelai_core::kind_of`), never from the text.
use super::*;
use crate::insights_page::{action_name, commas, tally_bar};
use crate::ui::*;
use rune::{Color, El, col, el, icon, oklch, row, text};
use wheelai_core::{AppTally, Day, Kind};

/// Apps shown before Show all.
const FIRST_APPS: usize = 8;

/// Each kind's colour in the bar: the same lightness, so none stands out, and at least 3:1
/// against the card (checked below). Each row also has the kind's icon, so colour is never the
/// only cue.
pub fn kind_colour(p: Paint, k: Kind) -> Color {
    let l = if p.dark { 0.76 } else { 0.56 };
    let (c, h) = match k {
        Kind::Prompts => (0.14, 295.),
        Kind::Messages => (0.12, 245.),
        Kind::Emails => (0.15, 35.),
        Kind::Documents => (0.11, 180.),
        Kind::Code => (0.14, 140.),
        Kind::Browser => (0.13, 80.),
        Kind::Other => (0., 0.),
    };
    oklch(l, c, h)
}
fn kind_icon(k: Kind) -> &'static rune::Icon {
    match k {
        Kind::Prompts => &ROBOT,
        Kind::Messages => &CHAT,
        Kind::Emails => &MAIL,
        Kind::Documents => &FILE_TEXT,
        Kind::Code => &CODE,
        Kind::Browser => &GLOBE,
        Kind::Other => &DOTS,
    }
}
/// Where to try a kind with nothing yet, for Try ›.
fn try_in(k: Kind) -> &'static str {
    let mac = cfg!(target_os = "macos");
    match k {
        Kind::Prompts => "Select a prompt in ChatGPT or Claude,",
        Kind::Messages => "Select a message in Slack or Teams,",
        Kind::Emails if mac => "Select a reply in Mail or Outlook,",
        Kind::Emails => "Select a reply in Outlook,",
        Kind::Documents if mac => "Select a paragraph in Notes or Word,",
        Kind::Documents => "Select a paragraph in Word or Notepad,",
        Kind::Code => "Select a code comment or a commit message,",
        Kind::Browser | Kind::Other => "",
    }
}
/// What you rewrite: one bar split by kind, then a key of each kind's share in two columns.
/// Kinds with nothing yet are listed after, each with Try › and its tip, except In a browser and
/// Other.
pub fn kinds(s: &State, p: Paint, d: &Day) -> El {
    let counts: Vec<(Kind, u32)> = Kind::ALL
        .into_iter()
        .map(|k| (k, d.kinds.get(k.id()).copied().unwrap_or(0)))
        .collect();
    let total: u32 = counts.iter().map(|c| c.1).sum();
    if total == 0 {
        return el();
    }
    let share = |n: u32| ((n as f32 / total as f32) * 100.).round().max(1.) as u32;
    let used: Vec<(Kind, u32)> = counts.iter().copied().filter(|c| c.1 > 0).collect();
    let said: Vec<String> = used
        .iter()
        .map(|(k, n)| format!("{} {}%", k.name(), share(*n)))
        .collect();
    let mut rows = vec![
        col()
            .px(14.)
            .py(14.)
            .gap(14.)
            .role("img")
            .label(said.join(", "))
            .child(kinds_bar(p, &used))
            .child(kinds_key(p, &used, share)),
    ];
    let untried: Vec<Kind> = counts
        .iter()
        .filter(|(k, n)| *n == 0 && !try_in(*k).is_empty())
        .map(|c| c.0)
        .collect();
    if !untried.is_empty() {
        rows.push(untried_kinds(s, p, &untried))
    }
    if d.kinds.get(Kind::Browser.id()).is_some_and(|n| *n > 0) {
        rows.push(col().px(14.).py(10.).child(note(
            p,
            "Browsers count as one: WheelAI doesn't look at which site you're on.",
        )))
    }
    group(p, "kinds", "What you rewrite", rows)
}
/// One bar, split by how much of each kind there is.
fn kinds_bar(p: Paint, used: &[(Kind, u32)]) -> El {
    let mut bar = row().h(12.).gap(3.).a11y_hidden();
    for (k, n) in used {
        bar = bar.child(
            el().h_full()
                .grow(*n as f32)
                .min_w(6.)
                .radius(4.)
                .fill(kind_colour(p, *k)),
        )
    }
    bar
}
/// Each kind's share, two to a line, in the bar's order.
fn kinds_key(p: Paint, used: &[(Kind, u32)], share: impl Fn(u32) -> u32) -> El {
    let mut key = col().gap(10.).a11y_hidden();
    for pair in used.chunks(2) {
        let mut line = row().gap(24.);
        for (k, n) in pair {
            line = line.child(
                row()
                    .grow(1.)
                    .flex_basis(0.)
                    .min_w(0.)
                    .gap(8.)
                    .center_y()
                    .child(icon(kind_icon(*k), 15.).color(kind_colour(p, *k)))
                    .child(label(p, k.name()).grow(1.).shrink())
                    .child(
                        text(format!("{}%", share(*n)))
                            .font(LABEL)
                            .color(p.t.text_secondary),
                    ),
            )
        }
        if pair.len() == 1 {
            line = line.child(el().grow(1.).flex_basis(0.))
        }
        key = key.child(line)
    }
    key
}
/// Kinds with nothing yet, each opening a tip on where to try it.
fn untried_kinds(s: &State, p: Paint, untried: &[Kind]) -> El {
    let mut tries = row()
        .px(14.)
        .py(10.)
        .gap(8.)
        .center_y()
        .flex_wrap()
        .child(note(p, "Not tried yet:"));
    for k in untried {
        let (k, open) = (*k, s.insights_tip == Some(*k));
        tries = tries.child(
            button(p, format!("{} ›", k.name()), move |s: &mut State| {
                s.insights_tip = if open { None } else { Some(k) }
            })
            .key(k.id()),
        )
    }
    let mut tip = col().child(tries);
    if let Some(k) = s.insights_tip.filter(|k| untried.contains(k)) {
        let (verb, caps) = views::opener(s, true);
        tip = tip.child(
            row()
                .px(14.)
                .pb(12.)
                .gap(8.)
                .center_y()
                .flex_wrap()
                .child(
                    icon(kind_icon(k), 15.)
                        .color(kind_colour(p, k))
                        .a11y_hidden(),
                )
                .child(note(p, format!("{} then {verb}", try_in(k))))
                .children(views::keys(p, caps)),
        )
    }
    tip
}

/// Where you use it: the apps results went to, most first, each with its kind and top actions.
pub fn apps(s: &State, p: Paint, d: &Day) -> El {
    if !s.settings.count_apps {
        return group(
            p,
            "apps",
            "Where you use it",
            [item(
                p,
                "Apps aren't counted",
                "Turn on Count which apps, below, to see the apps you use WheelAI in.",
                el(),
            )],
        );
    }
    let mut list: Vec<(&String, &AppTally)> =
        d.apps.iter().filter(|(_, a)| a.results > 0).collect();
    if list.is_empty() {
        return el();
    }
    list.sort_by(|a, b| b.1.results.cmp(&a.1.results).then(a.1.name.cmp(&b.1.name)));
    let most = list[0].1.results;
    let more = list.len().saturating_sub(FIRST_APPS);
    let shown = if s.insights_all_apps {
        list.len()
    } else {
        FIRST_APPS
    };
    let mut rows: Vec<El> = list
        .into_iter()
        .take(shown)
        .map(|(id, a)| {
            let mut said = vec![];
            if let Some(k) = Kind::from_id(&a.kind) {
                said.push(k.name().to_string())
            }
            let mut by: Vec<_> = a.by.iter().filter(|(_, n)| **n > 0).collect();
            by.sort_by(|x, y| y.1.cmp(x.1).then(x.0.cmp(y.0)));
            said.extend(
                by.iter()
                    .take(2)
                    .map(|(act, n)| format!("{} {}", action_name(s, act), commas(**n as u64))),
            );
            lead_item(
                p,
                apps::app_icon(s, p, Some(id)),
                a.name.as_str(),
                &said.join(" · "),
                tally_bar(p, a.results, most),
            )
            .key(id.as_str())
        })
        .collect();
    if more > 0 {
        let all = s.insights_all_apps;
        rows.push(item(
            p,
            if all {
                "Showing every app".to_string()
            } else {
                format!("{more} more {}", if more == 1 { "app" } else { "apps" })
            },
            "",
            button(
                p,
                if all { "Show fewer" } else { "Show all" },
                move |s: &mut State| s.insights_all_apps = !all,
            ),
        ))
    }
    rows.push(item(
        p,
        "Keep WheelAI out of an app",
        "Choose the apps in Settings ▸ Never use in.",
        button(p, "Open Settings", |s: &mut State| s.go(Tab::Settings)),
    ));
    group(p, "apps", "Where you use it", rows)
}
/// Count which apps, and Forget apps once it's off.
pub fn count_apps(s: &State, p: Paint) -> Vec<El> {
    let on = s.settings.count_apps;
    let mut rows = vec![item(
        p,
        "Count which apps",
        if on {
            "Notes the app each result went to, by its name. Kinds of text are counted either way."
        } else {
            "Off: kinds of text are still counted, but not which apps."
        },
        switch(p, "Count which apps", on, move |s: &mut State| {
            s.change(|p| p.count_apps = !on)
        }),
    )];
    if !on && s.tally.stats.has_apps() {
        rows.push(item(
            p,
            "Forget apps",
            "Removes the apps already counted and keeps everything else.",
            button(p, "Forget apps", |s: &mut State| s.forget_apps()),
        ))
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kind_colours_stand_out_from_the_card() {
        for dark in [false, true] {
            let p = paint(if dark { "Dark" } else { "Light" }, false);
            for k in Kind::ALL {
                let r = crate::ui::paint::tests::contrast(kind_colour(p, k), p.t.card, p.t.card);
                assert!(r >= 3., "{} ({dark}): {r:.2}", k.name());
            }
        }
    }
    #[test]
    fn every_kind_has_its_own_icon_and_a_tip_where_one_helps() {
        let names: std::collections::HashSet<_> =
            Kind::ALL.iter().map(|k| kind_icon(*k).name).collect();
        assert_eq!(names.len(), Kind::ALL.len());
        assert!(try_in(Kind::Browser).is_empty() && try_in(Kind::Other).is_empty());
        assert!(try_in(Kind::Emails).ends_with(','));
    }
}
