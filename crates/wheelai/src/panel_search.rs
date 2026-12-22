//! Search on the wheel: find any action by name and run it, or create one when none fits. It's
//! the language picker's field, highlight and keys, listing actions instead of languages.
use crate::panel::{Mode, Panel, SHOWN, glass, guide, hint, picker_key};
use crate::ui::*;
use rune::{El, Tx, col, el, icon, row, text, text_input};

/// An action Search can find: its id, its name and the short line under its name.
pub type Entry = (String, String, String);

/// The actions matching `query`, as places in `library`, best first: names that start with it,
/// then names with a word that does, then names holding it anywhere, then short lines holding
/// it. With nothing typed, the actions that aren't on the wheel, in the library's order.
pub fn rank(query: &str, library: &[Entry], wheel: &[(String, String)]) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..library.len())
            .filter(|&i| !wheel.iter().any(|w| w.0 == library[i].0))
            .collect();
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
    /// Turns the wheel into Search, with `typed` already in the field.
    pub(crate) fn open_search(&mut self, typed: &str, tx: &mut Tx) {
        self.mode = Mode::Search;
        self.input = rune::TextEdit::new(typed);
        tx.focus("search", true)
    }
}
/// The search field and what it finds.
pub fn view(panel: &Panel, p: Paint) -> El {
    let field = row()
        .h(36.)
        .px(10.)
        .gap(8.)
        .center_y()
        .child(guide(26., std::f32::consts::PI))
        .child(
            text_input(&panel.input, BODY)
                .key("search")
                .label("Search actions")
                .placeholder("Search actions…", p.t.text_secondary)
                .color(p.t.text)
                .grow(1.)
                .single_line()
                .on_edit(|p: &mut Panel| &mut p.input)
                .on_physical_input(picker_key)
                .on_submit(|p: &mut Panel, _: &mut Tx| p.submit()),
        );
    let found = panel.results();
    let at = panel.picked().min(found.len().saturating_sub(1));
    let first = at.saturating_sub(SHOWN - 1);
    let mut rows = col().gap(2.);
    for (k, &i) in found.iter().enumerate().skip(first).take(SHOWN) {
        let (id, name, blurb) = &panel.library[i];
        let on_wheel = panel.actions.iter().position(|a| a.0 == *id);
        let run = id.clone();
        let mut r = row()
            .key(format!("found-{id}"))
            .role("button")
            .label(name.clone())
            .focusable(true)
            .h(40.)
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
        if k == at {
            r = r.fill(p.t.control_track)
        }
        rows = rows.child(r)
    }
    if found.is_empty() {
        let typed = panel.input.text.trim();
        let none = if typed.is_empty() {
            "Every action is on the wheel".to_string()
        } else {
            format!("No action called “{typed}”")
        };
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
        .child(rows)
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
        let wheel = [("grammar".to_string(), "Fix grammar".to_string())];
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
        // Typed searches find actions on the wheel too; nothing typed lists only the others.
        assert_eq!(ids("fix"), ["grammar"]);
        assert_eq!(ids("  "), ["friendly", "professional", "expand", "user-1"]);
        assert!(ids("zebra").is_empty());
    }
}
