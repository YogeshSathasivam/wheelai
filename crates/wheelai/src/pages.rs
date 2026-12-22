//! The Actions page: your wheel, the library of every action, and how the actions show and
//! translate.
use super::*;
use crate::ui::*;
use rune::{El, PopupItem, PopupMenu, Tx, col, el, icon, row, text};
use wheelai_core::WHEEL_MAX;

/// What an action does, in the words the wheel uses; a saved action's own instruction, and the
/// start of a built-in's prompt once it's rewritten.
fn detail(s: &State, id: &str) -> String {
    match s.settings.saved.iter().find(|a| a.id == id) {
        Some(a) => a.instruction.clone(),
        None if s.settings.edited(id) => format!(
            "Your prompt: {}",
            crate::reaction::first_line(s.settings.prompt(id).unwrap_or_default())
        ),
        None => crate::reaction::blurb(id, &s.settings.language, None) + ".",
    }
}
pub fn actions(s: &State, p: Paint) -> Page {
    let own = own_icons(&s.settings);
    let mut library = vec![];
    let built_in = s
        .settings
        .actions()
        .into_iter()
        .skip(2)
        .filter(|(id, _)| !id.starts_with("user-"));
    for (id, name) in built_in {
        let about = detail(s, &id);
        let glyph = action_icon(&id, &own);
        // A built-in action's prompt opens under its row. Rows without one keep the pen's room,
        // so every row's place lines up.
        let pen = match wheelai_core::default_prompt(&id) {
            Some(_) => crate::prompts::pen(s, p, &id, &name),
            None => el().size(28., 28.),
        };
        let control = line().gap(6.).child(place(s, p, &id)).child(pen);
        let on = s.settings.wheel.contains(&id);
        let head = lead_item(p, mark(p, glyph, on), name.clone(), &about, control);
        library.push(if s.prompt_for.as_deref() == Some(id.as_str()) {
            col()
                .key(id.as_str())
                .child(head)
                .child(crate::prompts::editor(s, p, &id, &name))
        } else {
            head.key(id.as_str())
        })
    }
    let create = primary(p, "Create action", |s: &mut State, tx: &mut Tx| {
        s.create_action(crate::action_form::Origin::Library);
        tx.focus("action-name", true)
    })
    .h(24.);
    let mut page = Page::new().child(crate::wheel_editor::section(s, p)).child(
        col()
            .key("library")
            .gap(8.)
            .child(
                row()
                    .justify_between()
                    .center_y()
                    .child(heading(p, "Library"))
                    .child(create),
            )
            .child(group(p, "built-in", "", library)),
    );
    if !s.settings.saved.is_empty() {
        page = page.child(yours(s, p))
    }
    page.child(options(s, p))
}
/// An action's icon in the Library: on mint when it's on the wheel, in a quiet outline when it
/// isn't, so the actions you could add stand apart at a glance.
fn mark(p: Paint, glyph: &'static rune::Icon, on: bool) -> El {
    let chip = el().size(28., 28.).radius(14.).center().a11y_hidden();
    if on {
        chip.fill(p.accent.alpha(if p.dark { 0.16 } else { 0.1 }))
            .child(icon(glyph, 15.).color(p.accent))
    } else {
        chip.border(1., p.t.separator)
            .child(icon(glyph, 15.).color(p.t.text_secondary))
    }
}
/// Where action `id` stands with the wheel: on it, at a place; addable; or not, as it's full.
fn place(s: &State, p: Paint, id: &str) -> El {
    let wheel = &s.settings.wheel;
    if let Some(k) = wheel.iter().position(|v| v == id) {
        return text(format!("On the wheel · {}", k + 1))
            .font(SMALL)
            .color(p.t.text_secondary);
    }
    if !s.settings.wheelable(id) {
        return el();
    }
    if wheel.len() >= WHEEL_MAX {
        return text("Wheel full")
            .font(SMALL)
            .color(p.t.text_secondary)
            .help("Remove an action from your wheel first");
    }
    let id = id.to_string();
    button(p, "Add to wheel", move |s: &mut State| {
        s.edit_wheel(|p| p.add_to_wheel(&id))
    })
    .h(24.)
}
/// How the actions show, and where Translate translates to.
fn options(s: &State, p: Paint) -> El {
    let current = if s.settings.language.is_empty() {
        "Ask each time".to_string()
    } else {
        s.settings.language.clone()
    };
    let language = row()
        .key("language")
        .role("button")
        .label(format!("Translate into: {current}"))
        .focusable(true)
        .h(28.)
        .pl(10.)
        .pr(8.)
        .gap(6.)
        .radius(7.)
        .center_y()
        .hover_fill(p.t.control_track)
        .press_scale(0.97)
        .on_press(|s: &mut State, tx: &mut Tx| s.pick_language(tx))
        .child(text(current).font(MEDIUM).color(p.t.text).a11y_hidden())
        .child(icon(&CHEVRON, 12.).color(p.t.text_secondary));
    group(
        p,
        "options",
        "Options",
        [
            item(
                p,
                "Show actions as a list",
                "Instead of the wheel.",
                switch(
                    p,
                    "Show actions as a list",
                    s.settings.list,
                    |s: &mut State| s.change(|p| p.list = !p.list),
                ),
            ),
            item(
                p,
                "Translate into",
                if s.settings.language.is_empty() {
                    "Translate asks, starting with your last language."
                } else {
                    "Translate always uses this language."
                },
                language,
            ),
        ],
    )
}
/// Your own actions, under the built-in ones: each with where it stands with the wheel, its
/// switch, and Edit and Delete.
fn yours(s: &State, p: Paint) -> El {
    let mut rows = vec![];
    for (i, a) in s.settings.saved.iter().enumerate() {
        let controls = line()
            .gap(2.)
            .child(place(s, p, &a.id))
            .child(el().w(6.))
            .child(switch(p, &a.name, a.enabled, move |s: &mut State| {
                s.change(|p| {
                    let a = &mut p.saved[i];
                    a.enabled = !a.enabled;
                    if !a.enabled {
                        let id = a.id.clone();
                        p.unpin(&id)
                    }
                })
            }))
            .child(el().w(6.))
            .child(tool(
                p,
                &PEN,
                &format!("Edit {}", a.name),
                move |s: &mut State, tx: &mut Tx| {
                    let id = s.settings.saved[i].id.clone();
                    s.edit_action(&id);
                    tx.focus("action-name", true)
                },
            ))
            .child(tool(
                p,
                &TRASH,
                &format!("Delete {}", a.name),
                move |s: &mut State| {
                    let confirm =
                        format!("Click delete again to remove {}", s.settings.saved[i].name);
                    if s.status == confirm {
                        s.change(|p| {
                            let a = p.saved.remove(i);
                            p.unpin(&a.id)
                        })
                    } else {
                        s.status = confirm
                    }
                },
            ));
        let on = s.settings.wheel.contains(&a.id);
        rows.push(
            lead_item(
                p,
                mark(p, own_icon(&a.icon), on),
                a.name.clone(),
                &a.instruction,
                controls,
            )
            .key(a.id.as_str()),
        )
    }
    group(p, "yours", "Yours", rows)
}
impl State {
    /// The default translation language: ask each time, or always one language.
    fn pick_language(&mut self, tx: &mut Tx) {
        let current = self.settings.language.clone();
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("ask", "Ask each time").checked(current.is_empty()))
            .separator();
        for (name, _) in wheelai_core::LANGUAGES {
            menu = menu.item(PopupItem::new(*name, *name).checked(*name == current))
        }
        tx.popup_menu(menu, "language", |s: &mut State, picked, _| {
            if let Some(lang) = picked {
                let lang = if lang == "ask" { "" } else { lang }.to_string();
                s.change(|p| p.language = lang)
            }
        });
    }
}
