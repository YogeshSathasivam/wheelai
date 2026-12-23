//! Search on the wheel: find any action by name and run it, or create one when none fits. It's
//! the language picker's field, highlight and keys, listing actions instead of languages.
use crate::panel::{Mode, Panel, glass, hint, picker};
use crate::ui::*;
use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};

/// An action Search can find: its id, its name and the short line under its name.
pub type Entry = (String, String, String);

/// A row, the gap between rows, and how many rows fit before the list scrolls.
const ROW: f32 = 40.;
const GAP: f32 = 2.;
const ROWS: f32 = 7.;
/// How far the list fades where more is hidden. The highlight stops short of it.
const FADE: f32 = 16.;

/// The actions matching `query`, as places in `library`, best first: names that start with it,
/// then names with a word that does, then names holding it anywhere, then short lines holding
/// it. With nothing typed, every action: the ones that aren't on the wheel in the library's
/// order, as Search is the only way to them here, then the wheel's own in its order.
pub fn rank(query: &str, library: &[Entry], wheel: &[(String, String)]) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        let on_wheel = |i: &usize| wheel.iter().position(|w| w.0 == library[*i].0);
        let mut all: Vec<usize> = (0..library.len()).collect();
        // `None`, off the wheel, sorts first, and the sort keeps the library's order among them.
        all.sort_by_key(on_wheel);
        return all;
    }
    let mut found: Vec<(u8, usize)> = library
        .iter()
        .enumerate()
        .filter_map(|(i, (_, name, blurb))| {
            let name = name.to_lowercase();
            let score = if name.starts_with(&q) {
                0
            } else if name
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w.starts_with(&q))
            {
                1
            } else if name.contains(&q) {
                2
            } else if blurb.to_lowercase().contains(&q) {
                3
            } else {
                return None;
            };
            Some((score, i))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}
impl Panel {
    /// The actions Search lists for what's typed.
    pub(crate) fn results(&self) -> Vec<usize> {
        rank(&self.input.text, &self.library, &self.actions)
    }
    /// Scrolls the list to the highlighted action, when it's out of view.
    pub(crate) fn show_pick(&self, tx: &mut Tx) {
        if let Some(&i) = self.results().get(self.picked()) {
            tx.scroll_into_view(row_key(&self.library[i].0))
        }
    }
    /// Turns the wheel into Search, with `typed` already in the field.
    pub(crate) fn open_search(&mut self, typed: &str, tx: &mut Tx) {
        self.mode = Mode::Search;
        self.search_for(typed);
        tx.focus("search", true)
    }
}
fn row_key(id: &str) -> String {
    format!("found-{id}")
}
/// The search field and what it finds.
pub fn view(panel: &Panel, p: Paint) -> El {
    let field = picker(panel, p, "search", "Search actions");
    let found = panel.results();
    let at = panel.picked().min(found.len().saturating_sub(1));
    let mut rows = col().gap(GAP);
    for (k, &i) in found.iter().enumerate() {
        let (id, name, blurb) = &panel.library[i];
        let on_wheel = panel.actions.iter().position(|a| a.0 == *id);
        let run = id.clone();
        let mut r = row()
            .key(row_key(id))
            .role("button")
            .label(name.clone())
            .focusable(true)
            .h(ROW)
            .px(10.)
            .gap(10.)
            .radius(8.)
            .center_y()
            .hover_fill(p.t.control_track)
            .press_scale(0.98)
            .on_press(move |p: &mut Panel| p.run(run.clone(), String::new()))
            .child(icon(action_icon(id, &panel.own), 15.).color(p.t.text))
            .child(
                col()
                    .grow(1.)
                    .shrink()
                    .child(text(name.clone()).font(MEDIUM).color(p.t.text).truncate())
                    .child(
                        text(blurb.clone())
                            .font(SMALL)
                            .color(p.t.text_secondary)
                            .truncate(),
                    )
                    .a11y_hidden(),
            );
        // An action on the wheel shows its number there, so the next time takes one key.
        if let Some(n) = on_wheel {
            r = r.child(hint(p, &(n + 1).to_string()))
        }
        rows = rows.child(p.at_row(r, k == at))
    }
    if found.is_empty() {
        let typed = panel.input.text.trim();
        let none = format!("No action called “{typed}”");
        rows = rows
            .child(row().h(32.).px(10.).center_y().child(hint(p, &none)))
            .child(
                row()
                    .key("create")
                    .role("button")
                    .label("Create an action")
                    .focusable(true)
                    .h(32.)
                    .px(10.)
                    .gap(10.)
                    .radius(8.)
                    .center_y()
                    .hover_fill(p.t.control_track)
                    .press_scale(0.98)
                    .on_press(|p: &mut Panel| p.add())
                    .child(icon(&PLUS, 15.).color(p.t.text))
                    .child(
                        text("Create an action")
                            .font(MEDIUM)
                            .color(p.t.text)
                            .a11y_hidden(),
                    )
                    .child(el().grow(1.)),
            )
    }
    glass(p, col())
        .key("finder")
        .w(320.)
        .gap(4.)
        .padding(6.)
        .radius(14.)
        .transition(pop())
        .child(field)
        .child(
            // A new search starts at the top of a new list.
            rows.key(format!("results-{}", panel.input.text))
                .max_h(ROWS * (ROW + GAP) - GAP)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(FADE)
                .scroll_margin(FADE),
        )
        .child(
            row()
                .px(10.)
                .pt(4.)
                .pb(2.)
                .child(hint(p, crate::os::SEARCH_HINT)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(id: &str, name: &str, blurb: &str) -> Entry {
        (id.into(), name.into(), blurb.into())
    }
    #[test]
    fn names_that_start_with_it_come_first() {
        let library = [
            entry("friendly", "Friendly", "Warm and conversational"),
            entry("professional", "Professional", "Polished for work"),
            entry("grammar", "Fix grammar", "Fix spelling and grammar"),
            entry("expand", "Expand", "Add clarity and detail"),
            entry("user-1", "Be friendly", "Answer in a line"),
        ];
        let wheel = [("grammar", "Fix grammar"), ("friendly", "Friendly")]
            .map(|(id, name)| (id.to_string(), name.to_string()));
        let ids = |q: &str| {
            rank(q, &library, &wheel)
                .into_iter()
                .map(|i| library[i].0.as_str())
                .collect::<Vec<_>>()
        };
        // Start of the name, then start of a word, then anywhere, then the short line.
        assert_eq!(ids("fri"), ["friendly", "user-1"]);
        assert_eq!(ids("pro"), ["professional"]);
        assert_eq!(ids("PROFESSIONAL"), ["professional"]);
        assert_eq!(ids("ammar"), ["grammar"]);
        assert_eq!(ids("detail"), ["expand"]);
        assert_eq!(ids("fix"), ["grammar"]);
        // Nothing typed lists them all: the ones off the wheel, then the wheel's in its order.
        assert_eq!(
            ids("  "),
            ["professional", "expand", "user-1", "grammar", "friendly"]
        );
        assert!(ids("zebra").is_empty());
    }
}
