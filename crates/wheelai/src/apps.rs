//! Settings ▸ Never use in: the apps WheelAI keeps out of, and a picker of the installed apps,
//! searchable, each with its own icon and a checkbox.
use crate::{State, icons::*, ui::*};
use rune::{El, Pixels, ScrollSpec, TextEdit, col, el, icon, row, text};
use std::collections::{HashMap, HashSet};
use wheelai_platform::App;

/// Icon size in pixels: sharp at 28 points on a Retina screen.
const PX: u32 = 64;
/// Icons drawn per update, so they fill in as they're ready.
const BATCH: usize = 12;

pub struct Apps {
    /// The installed apps, as last read.
    pub list: Vec<App>,
    /// Icons drawn so far, by bundle ID, kept for the run.
    pub icons: HashMap<String, Pixels>,
    /// Whether the picker is open.
    pub open: bool,
    /// Whether the folders or icons are being read.
    pub loading: bool,
    pub search: TextEdit,
}
impl Default for Apps {
    fn default() -> Self {
        Self {
            list: vec![],
            icons: HashMap::new(),
            open: false,
            loading: false,
            search: TextEdit::new(""),
        }
    }
}

/// Whether an exclusion names this app: by bundle ID, or by name as typed before the picker.
fn names(exclusion: &str, app: &App) -> bool {
    exclusion.eq_ignore_ascii_case(&app.id) || exclusion.eq_ignore_ascii_case(&app.name)
}
/// Whether a search matches an app's name or bundle ID, ignoring case.
fn matches(query: &str, app: &App) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || app.name.to_lowercase().contains(&q) || app.id.to_lowercase().contains(&q)
}

impl State {
    /// Reads the Applications folders off the main thread, then draws the icons not drawn yet,
    /// a batch at a time, so the list shows at once and icons fill in.
    pub fn load_apps(&mut self) {
        if self.apps.loading {
            return;
        }
        self.apps.loading = true;
        let known: HashSet<String> = self.apps.icons.keys().cloned().collect();
        let h = self.handle();
        std::thread::spawn(move || {
            let list = wheelai_platform::installed_apps();
            let todo: Vec<(String, String)> = list
                .iter()
                .filter(|a| !known.contains(&a.id))
                .map(|a| (a.id.clone(), a.path.clone()))
                .collect();
            h.update(move |s, _| s.apps.list = list);
            for batch in todo.chunks(BATCH) {
                let drawn: Vec<(String, Vec<u8>)> = batch
                    .iter()
                    .filter_map(|(id, path)| {
                        Some((id.clone(), wheelai_platform::app_icon(path, PX)?))
                    })
                    .collect();
                h.update(move |s, _| {
                    for (id, rgba) in drawn {
                        s.apps.icons.insert(id, Pixels::from_rgba(PX, PX, rgba));
                    }
                });
            }
            h.update(|s, _| s.apps.loading = false);
        });
    }
    /// For previews: the apps and their icons read at once, with two kept out.
    pub fn preview_apps(&mut self) {
        self.apps.list = wheelai_platform::installed_apps();
        for a in &self.apps.list {
            if let Some(rgba) = wheelai_platform::app_icon(&a.path, PX) {
                self.apps
                    .icons
                    .insert(a.id.clone(), Pixels::from_rgba(PX, PX, rgba));
            }
        }
        self.settings.excluded = vec![crate::os::PREVIEW_SKIPPED.into(), "Bank Portal".into()];
    }
    /// Keeps WheelAI out of an app, by bundle ID or by a typed name.
    fn exclude(&mut self, app: String) {
        if app.is_empty() {
            return;
        }
        self.change(|p| {
            if !p.excluded.iter().any(|e| e.eq_ignore_ascii_case(&app)) {
                p.excluded.push(app.clone())
            }
        });
        if !self.settings.excluded.contains(&app) {
            return;
        }
        match self.forget_app(&app) {
            0 => {}
            1 => self.status = "Saved. 1 result from it was deleted from History.".into(),
            n => self.status = format!("Saved. {n} results from it were deleted from History."),
        }
    }
    /// Ticks or unticks an app in the picker.
    fn toggle_app(&mut self, app: &App) {
        if self.settings.excluded.iter().any(|e| names(e, app)) {
            self.change(|p| p.excluded.retain(|e| !names(e, app)))
        } else {
            self.exclude(app.id.clone())
        }
    }
}

/// The app's icon, or a soft square while it's drawn (or for a name typed by hand).
pub(crate) fn app_icon(s: &State, p: Paint, id: Option<&str>) -> El {
    match id.and_then(|id| s.apps.icons.get(id)) {
        Some(px) => el().size(28., 28.).pixels(px).a11y_hidden(),
        None => el()
            .size(28., 28.)
            .center()
            .a11y_hidden()
            .child(el().size(24., 24.).radius(6.).fill(p.t.control_track)),
    }
}

/// A checkbox look: filled with a check when ticked.
fn tick(p: Paint, on: bool) -> El {
    let b = el().size(18., 18.).radius(5.).center().a11y_hidden();
    if on {
        b.fill(p.brand)
            .transition(pop())
            .child(icon(&CHECK, 12.).color(p.on_brand))
    } else {
        b.border(1.5, p.box_edge())
    }
}

/// The rows of Settings ▸ Never use in.
pub fn rows(s: &State, p: Paint) -> Vec<El> {
    let excluded = &s.settings.excluded;
    let detail = if excluded.is_empty() {
        "WheelAI works in every app. Choose any it should stay out of."
    } else {
        "WheelAI won't read or change text in these apps."
    };
    let control = if s.apps.open {
        primary(p, "Done", |s: &mut State, tx: &mut rune::Tx| {
            s.apps.open = false;
            s.apps.search = TextEdit::new("");
            tx.focus("choose-apps", false)
        })
    } else {
        button(p, "Choose apps…", |s: &mut State, tx: &mut rune::Tx| {
            s.apps.open = true;
            s.load_apps();
            // Ready to type a name.
            tx.focus("app-search", false)
        })
        .help(format!(
            "Pick from the apps in your {}",
            crate::os::APP_FOLDERS
        ))
    };
    let mut rows =
        vec![item(p, "Apps to skip", detail, control.key("choose-apps")).key("apps-head")];
    if s.apps.open {
        rows.push(picker(s, p));
        return rows;
    }
    for (i, e) in excluded.iter().enumerate() {
        let app = s.apps.list.iter().find(|a| names(e, a));
        let (name, id) = match app {
            Some(a) => (a.name.clone(), a.id.as_str()),
            None => (e.clone(), ""),
        };
        rows.push(
            row()
                .key(e.as_str())
                .min_h(48.)
                .px(14.)
                .py(8.)
                .gap(12.)
                .center_y()
                .transition(rise())
                .child(app_icon(s, p, app.map(|a| a.id.as_str())))
                .child(words(p, name, id))
                .child(tool(p, &CLOSE, "Remove", move |s: &mut State| {
                    s.change(|p| {
                        p.excluded.remove(i);
                    })
                })),
        )
    }
    rows
}

fn words(p: Paint, name: String, id: &str) -> El {
    let mut c = col().gap(1.).grow(1.).shrink().child(label(p, name));
    if !id.is_empty() {
        c = c.child(note(p, id))
    }
    c
}

/// Search over a scrolling list of every installed app, each ticked when WheelAI stays out of it.
fn picker(s: &State, p: Paint) -> El {
    let query = s.apps.search.text.trim().to_string();
    let excluded = &s.settings.excluded;
    let mut list = col().key("app-list").py(4.);
    // Names typed by hand, which no installed app matches, are listed first so they can be unticked.
    let typed = excluded
        .iter()
        .filter(|e| !s.apps.list.iter().any(|a| names(e, a)))
        .filter(|e| e.to_lowercase().contains(&query.to_lowercase()));
    let mut shown = 0;
    for e in typed {
        let gone = e.clone();
        list = list.child(
            choice(s, p, e.clone(), "", None, true)
                .on_press(move |s: &mut State| s.change(|p| p.excluded.retain(|x| x != &gone))),
        );
        shown += 1;
    }
    for app in s.apps.list.iter().filter(|a| matches(&query, a)) {
        let on = excluded.iter().any(|e| names(e, app));
        let picked = app.clone();
        list = list.child(
            choice(s, p, app.name.clone(), &app.id, Some(&app.id), on)
                .on_press(move |s: &mut State| s.toggle_app(&picked)),
        );
        shown += 1;
    }
    if shown == 0 {
        list = list.child(no_apps(s, p, query))
    }
    col()
        .key("picker")
        .transition(rise())
        .child(
            col().px(14.).pt(4.).pb(8.).child(
                search(p, "app-search", &s.apps.search, "Search apps", |s| {
                    &mut s.apps.search
                })
                .w_full(),
            ),
        )
        .child(el().h(1.).fill(p.t.separator).a11y_hidden())
        .child(list.max_h(330.).scroll(ScrollSpec::default()))
}

/// Why the list is empty, with a way to skip an app by the name typed.
fn no_apps(s: &State, p: Paint, query: String) -> El {
    let words = if s.apps.loading {
        "Finding your apps…".to_string()
    } else if query.is_empty() {
        "No apps found. Type an app's name to keep WheelAI out of it.".to_string()
    } else {
        format!(
            "No app called “{query}” in your {}.",
            crate::os::APP_FOLDERS
        )
    };
    let mut empty = row()
        .key("no-apps")
        .px(14.)
        .py(12.)
        .gap(10.)
        .center_y()
        .child(
            text(words)
                .font(SMALL)
                .color(p.t.text_secondary)
                .wrap()
                .grow(1.)
                .shrink(),
        );
    if s.apps.loading {
        empty = empty.child(spinner(p, 14.))
    } else if !query.is_empty() {
        empty = empty.child(button(
            p,
            format!("Skip “{query}”"),
            move |s: &mut State| {
                s.exclude(query.clone());
                s.apps.search = TextEdit::new("")
            },
        ))
    }
    empty
}
/// One app in the picker: its icon, name and bundle ID, and a checkbox; the whole row ticks.
fn choice(s: &State, p: Paint, name: String, detail: &str, id: Option<&str>, on: bool) -> El {
    row()
        .key(format!(
            "app-{}",
            if detail.is_empty() {
                name.as_str()
            } else {
                detail
            }
        ))
        .role("checkbox")
        .label(name.clone())
        .checked(on)
        .focusable(true)
        .mx(6.)
        .px(8.)
        .py(6.)
        .gap(10.)
        .radius(8.)
        .center_y()
        .hover_fill(p.t.control_track)
        .child(app_icon(s, p, id))
        .child(words(p, name, detail))
        .child(tick(p, on))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(name: &str, id: &str) -> App {
        App {
            name: name.into(),
            id: id.into(),
            path: String::new(),
        }
    }
    #[test]
    fn exclusions_name_apps_by_id_or_typed_name() {
        let slack = app("Slack", "com.tinyspeck.slackmacgap");
        assert!(names("com.tinyspeck.slackmacgap", &slack));
        assert!(names("slack", &slack));
        assert!(!names("Notes", &slack));
        assert!(matches("", &slack));
        assert!(matches(" SLA", &slack));
        assert!(matches("tinyspeck", &slack));
        assert!(!matches("mail", &slack));
    }
}
