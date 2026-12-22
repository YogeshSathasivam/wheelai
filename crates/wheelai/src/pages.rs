//! The Actions page: the wheel's eight positions, how actions show and translate, custom
//! actions and the action library.
use super::*;
use crate::mascot::{Mood, angle, orbit, turn_to};
use crate::ui::*;
use rune::{El, PopupItem, PopupMenu, Tx, col, el, icon, oklch, row, text};

const PLATE: f32 = 188.;
/// Orbit a little larger than its plate, as on the overlay.
const ART: f32 = 206.;
/// The wedges' centres: 65 units of Orbit's 200, at this size.
const RING: f32 = 67.;
const SLOT: f32 = 36.;

/// A model of the overlay's wheel, Orbit itself: pick a wedge, then an action for it.
fn preview(s: &State, p: Paint) -> El {
    let own = own_icons(&s.settings);
    let c = PLATE / 2.;
    let ink = oklch(0.29, 0.042, 224.);
    let n = s.settings.wheel.len();
    let mut disc = el()
        .key("disc")
        .role("radiogroup")
        .label("Wheel positions")
        // The arrow keys go round the wheel, picking each position as they reach it.
        .focus_group()
        .focus_group_wrap(true)
        .on_focus_group_move(|s: &mut State, mv: rune::FocusGroupMove, _: &mut Tx| {
            s.pick_slot(mv.index)
        })
        .size(PLATE, PLATE)
        .radius(c)
        .fill(ink)
        .child(
            orbit(ART, Mood::Idle)
                .bare()
                .turn(s.slot_turn)
                .wedges(n)
                .gaze(angle(s.slot, n))
                .nudge(s.slot)
                .el()
                .absolute(c - ART / 2., c - ART / 2.)
                .a11y_hidden(),
        );
    for (i, id) in s.settings.wheel.iter().enumerate() {
        let a = angle(i, n);
        let on = s.slot == i;
        disc = disc.child(
            el().key(format!("slot{i}"))
                .role("radio")
                .label(format!("Position {}: {}", i + 1, s.settings.name(id)))
                .checked(on)
                .focusable(true)
                .size(SLOT, SLOT)
                .absolute(
                    c + a.sin() * RING - SLOT / 2.,
                    c - a.cos() * RING - SLOT / 2.,
                )
                .radius(SLOT / 2.)
                // A ring as well as Orbit's coral wedge, so the pick doesn't rest on colour.
                .border(2., if on { ink } else { rune::Color::TRANSPARENT })
                .center()
                .hover_scale(1.12)
                .press_scale(0.9)
                .help(s.settings.name(id))
                .on_press(move |s: &mut State| s.pick_slot(i))
                .child(
                    icon(action_icon(id, &own), 16.)
                        .color(ink)
                        .scale(if on { 1.15 } else { 1. })
                        .scale_motion(rune::Spring::new(0.3, 0.3)),
                ),
        )
    }
    let current = s.settings.wheel.get(s.slot).cloned().unwrap_or_default();
    row().px(18.).py(18.).gap(24.).center_y().child(disc).child(
        col()
            .gap(4.)
            .grow(1.)
            .shrink()
            .child(
                text(format!("Position {}", s.slot + 1))
                    .font(SMALL)
                    .color(p.t.text_secondary),
            )
            .child(
                text(s.settings.name(&current))
                    .key(current.as_str())
                    .font(TITLE)
                    .color(p.t.text)
                    .transition(rise()),
            )
            .child(note(
                p,
                "Pick a position here, then choose an action below to put there. Picking doesn't run anything.",
            )),
    )
}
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
    for (id, name) in s.settings.actions().into_iter().skip(2) {
        let about = detail(s, &id);
        let glyph = action_icon(&id, &own);
        let place = match s.settings.wheel.iter().position(|v| *v == id) {
            Some(k) if k == s.slot => status(p, "Here", p.good),
            Some(k) => text(format!("Position {}", k + 1))
                .font(SMALL)
                .color(p.t.text_secondary),
            None => button(p, "Use here", {
                let id = id.clone();
                move |s: &mut State| {
                    let slot = s.slot;
                    let id = id.clone();
                    s.change(|p| {
                        if let Some(at) = p.wheel.get_mut(slot) {
                            *at = id
                        }
                    })
                }
            }),
        };
        // A built-in action's prompt opens under its row. Rows without one keep the pen's room,
        // so every row's place lines up.
        if wheelai_core::default_prompt(&id).is_none() {
            let place = line().gap(6.).child(place).child(el().size(28., 28.));
            library.push(icon_item(p, glyph, name, &about, place));
            continue;
        }
        let control = line()
            .gap(6.)
            .child(place)
            .child(crate::prompts::pen(s, p, &id, &name));
        let head = icon_item(p, glyph, name.clone(), &about, control);
        library.push(if s.prompt_for.as_deref() == Some(id.as_str()) {
            col()
                .key(id.as_str())
                .child(head)
                .child(crate::prompts::editor(s, p, &id, &name))
        } else {
            head.key(id.as_str())
        })
    }
    Page::new()
        .child(group(p, "wheel", "", [preview(s, p)]))
        .child(options(s, p))
        .child(custom(s, p))
        .child(group(p, "library", "Library", library))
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
fn custom(s: &State, p: Paint) -> El {
    let editing = s.editing.is_some();
    let mut form = row()
        .px(14.)
        .py(10.)
        .gap(8.)
        .center_y()
        .child(field(p, "Action name", &s.name, "Name", |s| &mut s.name).w(130.))
        .child(
            field(
                p,
                "Instruction",
                &s.instruction,
                "What should it do?",
                |s| &mut s.instruction,
            )
            .grow(1.)
            .shrink(),
        )
        .child(button(
            p,
            if editing { "Update" } else { "Add" },
            save_action,
        ));
    if editing {
        form = form.child(tool(p, &CLOSE, "Stop editing", |s: &mut State| {
            s.editing = None;
            s.name = TextEdit::new("");
            s.instruction = TextEdit::new("");
            s.icon = String::new()
        }))
    }
    // The icon the action gets, picked from a short row.
    let picked = if s.icon.is_empty() {
        "sparkle"
    } else {
        s.icon.as_str()
    };
    let mut icons = line()
        .key("icons")
        .px(14.)
        .pb(10.)
        .gap(4.)
        .child(note(p, "Icon").w(40.));
    for (name, glyph) in OWN_ICONS {
        let on = name == picked;
        icons = icons.child(
            el().key(format!("icon-{name}"))
                .role("radio")
                .label(name.replace('-', " "))
                .checked(on)
                .focusable(true)
                .size(28., 28.)
                .radius(14.)
                .center()
                .fill(if on {
                    p.brand
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(if on { p.brand } else { p.t.control_track })
                .press_scale(0.9)
                .on_press(move |s: &mut State| s.icon = name.to_string())
                .child(icon(glyph, 15.).color(if on { p.on_brand } else { p.t.text_secondary })),
        )
    }
    let form = col().child(form).child(icons);
    let mut rows = vec![form];
    for (i, a) in s.settings.saved.iter().enumerate() {
        let controls = line()
            .gap(2.)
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
            .child(tool(p, &PEN, "Edit", move |s: &mut State| {
                let a = &s.settings.saved[i];
                s.name = TextEdit::new(&a.name);
                s.instruction = TextEdit::new(&a.instruction);
                s.icon = a.icon.clone();
                s.editing = Some(a.id.clone())
            }))
            .child(tool(p, &UP, "Move up", move |s: &mut State| {
                s.change(|p| p.saved.swap(i, i.saturating_sub(1)))
            }))
            .child(tool(p, &TRASH, "Delete", move |s: &mut State| {
                let confirm = format!("Click delete again to remove {}", s.settings.saved[i].name);
                if s.status == confirm {
                    s.change(|p| {
                        let a = p.saved.remove(i);
                        p.unpin(&a.id)
                    });
                    s.editing = None
                } else {
                    s.status = confirm
                }
            }));
        rows.push(
            icon_item(
                p,
                own_icon(&a.icon),
                a.name.clone(),
                &a.instruction,
                controls,
            )
            .key(a.id.as_str()),
        )
    }
    group(p, "custom", "Your actions", rows)
}
impl State {
    /// Picks a position on the Actions page's wheel; its coral wedge turns the short way there.
    fn pick_slot(&mut self, i: usize) {
        self.slot = i;
        self.slot_turn = turn_to(self.slot_turn, i, self.settings.wheel.len())
    }
}
pub fn save_action(s: &mut State) {
    let id = s.editing.clone().unwrap_or_else(|| {
        format!(
            "user-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        )
    });
    let name = s.name.text.trim().to_string();
    let instruction = s.instruction.text.trim().to_string();
    // The spark is the default, which stays out of the file.
    let icon = if s.icon == "sparkle" {
        String::new()
    } else {
        s.icon.clone()
    };
    if name.is_empty() || instruction.is_empty() {
        s.status = "Add a name and an instruction".into();
        return;
    }
    s.change(|p| {
        if let Some(a) = p.saved.iter_mut().find(|a| a.id == id) {
            a.name = name;
            a.instruction = instruction;
            a.icon = icon
        } else {
            p.saved.push(wheelai_core::Saved {
                id,
                name,
                instruction,
                enabled: true,
                icon,
            })
        }
    });
    if s.status == "Saved" {
        s.editing = None;
        s.name = TextEdit::new("");
        s.instruction = TextEdit::new("");
        s.icon = String::new()
    }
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
