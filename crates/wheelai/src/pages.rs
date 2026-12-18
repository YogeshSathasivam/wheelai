//! The Actions page: the wheel's eight positions, the action library and custom actions.
use super::*;
use crate::ui::*;
use rune::{Color, El, col, el, icon, row, text};

const DISC: f32 = 184.;
const SLOT: f32 = 38.;
const RING: f32 = 64.;

fn slot_at(i: usize) -> (f32, f32) {
    let a = std::f32::consts::FRAC_PI_4 * i as f32;
    let c = (DISC - SLOT) / 2.;
    (c + a.sin() * RING, c - a.cos() * RING)
}
/// A small model of the wheel: pick a position, then an action for it.
fn preview(s: &State, p: Paint) -> El {
    let mut disc = el()
        .key("disc")
        .size(DISC, DISC)
        .radius(DISC / 2.)
        .fill(p.t.control_track);
    for (i, id) in s.settings.wheel.iter().enumerate() {
        let (x, y) = slot_at(i);
        let on = s.slot == i;
        disc = disc.child(
            el().key(format!("slot{i}"))
                .role("radio")
                .label(format!("Position {}: {}", i + 1, s.settings.name(id)))
                .checked(on)
                .focusable(true)
                .size(SLOT, SLOT)
                .absolute(x, y)
                .radius(SLOT / 2.)
                .center()
                .fill(if on { p.brand } else { p.t.card })
                .border(
                    1.,
                    if on {
                        Color::TRANSPARENT
                    } else {
                        p.t.card_border
                    },
                )
                .motion(ARRIVE)
                .hover_scale(1.08)
                .press_scale(0.94)
                .help(s.settings.name(id))
                .on_press(move |s: &mut State| s.slot = i)
                .child(icon(action_icon(id), 16.).color(if on { p.on_brand } else { p.t.text })),
        )
    }
    let current = &s.settings.wheel[s.slot];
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
                text(s.settings.name(current))
                    .key(current.as_str())
                    .font(TITLE)
                    .color(p.t.text)
                    .transition(rise()),
            )
            .child(note(
                p,
                "Pick a position, then choose an action below to put there.",
            )),
    )
}
fn detail(s: &State, id: &str) -> String {
    match id {
        "translate" => "Into your chosen language.".into(),
        "custom" => "Type an instruction each time.".into(),
        _ => wheelai_core::ACTIONS
            .iter()
            .find(|a| a.0 == id)
            .map(|a| a.2.to_string())
            .or_else(|| {
                s.settings
                    .saved
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| a.instruction.clone())
            })
            .unwrap_or_default(),
    }
}
pub fn actions(s: &State, p: Paint) -> El {
    let mut library = vec![];
    for (id, name) in s.settings.actions().into_iter().skip(2) {
        let about = detail(s, &id);
        let control = match s.settings.wheel.iter().position(|v| *v == id) {
            Some(k) if k == s.slot => status(p, "Here", p.good),
            Some(k) => text(format!("Position {}", k + 1))
                .font(SMALL)
                .color(p.t.text_secondary),
            None => button(p, "Use here", move |s: &mut State| {
                let slot = s.slot;
                let id = id.clone();
                s.change(|p| p.wheel[slot] = id)
            }),
        };
        library.push(item(p, name, &about, control))
    }
    col()
        .gap(24.)
        .child(group(p, "wheel", "", [preview(s, p)]))
        .child(group(p, "library", "Library", library))
        .child(custom(s, p))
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
            s.instruction = TextEdit::new("")
        }))
    }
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
        rows.push(item(p, a.name.clone(), &a.instruction, controls).key(a.id.as_str()))
    }
    group(p, "custom", "Your actions", rows)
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
    if name.is_empty() || instruction.is_empty() {
        s.status = "Add a name and an instruction".into();
        return;
    }
    s.change(|p| {
        if let Some(a) = p.saved.iter_mut().find(|a| a.id == id) {
            a.name = name;
            a.instruction = instruction
        } else {
            p.saved.push(wheelai_core::Saved {
                id,
                name,
                instruction,
                enabled: true,
            })
        }
    });
    if s.status == "Saved" {
        s.editing = None;
        s.name = TextEdit::new("");
        s.instruction = TextEdit::new("")
    }
}
