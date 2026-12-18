//! The Actions and Privacy pages of the preferences window.
use super::*;
use crate::ui::*;
use crate::views::access_chip;
use rune::{
    El, col, el, icon, row, text,
    tok::{motion, type_},
};

const DISC: f32 = 212.;
const SLOT: f32 = 44.;
const RING: f32 = 78.;

fn slot_at(i: usize) -> (f32, f32) {
    let a = std::f32::consts::FRAC_PI_4 * i as f32;
    let c = (DISC - SLOT) / 2.;
    (c + a.sin() * RING, c - a.cos() * RING)
}
/// A small working model of the wheel: pick a position, then an action for it.
fn preview(s: &State, p: Paint) -> El {
    let (x, y) = slot_at(s.slot);
    let mut disc = el()
        .key("disc")
        .size(DISC, DISC)
        .radius(DISC / 2.)
        .fill(p.t.control_track)
        .border(1., p.t.card_border)
        .motion(motion::POP)
        .child(
            el().key("ring")
                .size(SLOT + 8., SLOT + 8.)
                .absolute(x - 4., y - 4.)
                .radius((SLOT + 8.) / 2.)
                .border(2., p.accent)
                .lead(motion::LEAD, motion::POP)
                .a11y_hidden(),
        );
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
                .fill(if on { p.accent } else { p.t.card })
                .shadow(1., 3., p.t.shadow_soft)
                .hover_scale(1.08)
                .press_scale(0.94)
                .help(s.settings.name(id))
                .on_press(move |s: &mut State| s.slot = i)
                .child(icon(action_icon(id), 18.).color(if on {
                    rune::Color::WHITE
                } else {
                    p.t.text
                })),
        )
    }
    disc = disc.child(
        el().absolute((DISC - 64.) / 2., (DISC - 64.) / 2.)
            .size(64., 64.)
            .child(logo(p, 64.).radius(32.)),
    );
    let current = &s.settings.wheel[s.slot];
    row()
        .px(18.)
        .py(18.)
        .gap(24.)
        .center_y()
        .child(disc)
        .child(
            col()
                .gap(6.)
                .grow(1.)
                .shrink()
                .child(
                    text(format!("POSITION {}", s.slot + 1))
                        .font(type_::SECTION.tracking(0.4))
                        .color(p.accent),
                )
                .child(
                    text(s.settings.name(current))
                        .font(HEADING)
                        .color(p.t.text),
                )
                .child(note(
                    p,
                    "Choose a position on the wheel, then place any action from the library below. Arrow keys move around the wheel when it is open.",
                )),
        )
}
fn detail(s: &State, id: &str) -> String {
    wheelai_core::ACTIONS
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
        .map(|d| match id {
            "translate" => "Translate into your chosen language.".into(),
            "custom" => "Type an instruction each time.".into(),
            _ => d,
        })
        .unwrap_or_default()
}
pub fn actions(s: &State, p: Paint) -> El {
    let mut library = vec![];
    for (id, name) in s.settings.actions().into_iter().skip(2) {
        let (glyph, about) = (action_icon(&id), detail(s, &id));
        let control = match s.settings.wheel.iter().position(|v| *v == id) {
            Some(k) if k == s.slot => chip(p, "Here", p.good),
            Some(k) => chip(p, format!("Position {}", k + 1), p.accent),
            None => button(p, "Place here", move |s: &mut State| {
                let slot = s.slot;
                let id = id.clone();
                s.change(|p| p.wheel[slot] = id)
            }),
        };
        library.push(icon_item(p, glyph, name, &about, control))
    }
    col()
        .gap(22.)
        .child(section(p, "wheel", "Wheel", [preview(s, p)]))
        .child(section(p, "library", "Library", library))
        .child(custom(s, p))
}
fn custom(s: &State, p: Paint) -> El {
    let editing = s.editing.is_some();
    let mut form = row()
        .px(14.)
        .py(12.)
        .gap(8.)
        .center_y()
        .child(field(p, "Action name", &s.name, "Name", |s| &mut s.name).w(140.))
        .child(
            field(
                p,
                "Instruction",
                &s.instruction,
                "Instruction for Codex",
                |s| &mut s.instruction,
            )
            .grow(1.)
            .shrink(),
        )
        .child(primary(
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
            .gap(4.)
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
        rows.push(icon_item(p, &SPARK, a.name.clone(), &a.instruction, controls).key(a.id.as_str()))
    }
    section(p, "custom", "Custom actions", rows)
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
pub fn privacy(s: &State, p: Paint) -> El {
    let open = button(p, "Open Settings", |_: &mut State| {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn();
    });
    let mut excluded = vec![
        row()
            .px(14.)
            .py(12.)
            .gap(8.)
            .center_y()
            .child(
                field(
                    p,
                    "Excluded app",
                    &s.exclusion,
                    "App name or bundle identifier",
                    |s| &mut s.exclusion,
                )
                .grow(1.)
                .shrink(),
            )
            .child(button(p, "Exclude", |s: &mut State| {
                let name = s.exclusion.text.trim().to_string();
                s.change(|p| {
                    if !p.excluded.contains(&name) {
                        p.excluded.push(name)
                    }
                });
                s.exclusion = TextEdit::new("")
            })),
    ];
    for (i, e) in s.settings.excluded.iter().enumerate() {
        excluded.push(
            item(
                p,
                e.clone(),
                "",
                tool(p, &TRASH, "Remove", move |s: &mut State| {
                    s.change(|p| {
                        p.excluded.remove(i);
                    })
                }),
            )
            .key(e.as_str()),
        )
    }
    col()
        .gap(22.)
        .child(section(
            p,
            "access",
            "Permissions",
            [
                icon_item(
                    p,
                    &SHIELD,
                    "Accessibility",
                    "Identifies and verifies the selected range before any edit.",
                    access_chip(p),
                ),
                item(
                    p,
                    "System Settings",
                    "Grant or revoke access at any time.",
                    open,
                ),
            ],
        ))
        .child(section(
            p,
            "promises",
            "What stays private",
            [
                icon_item(
                    p,
                    &CHECK,
                    "No draft history",
                    "WheelAI keeps no copies of your text.",
                    el(),
                ),
                icon_item(
                    p,
                    &CHECK,
                    "No clipboard or keystroke monitoring",
                    "Only your registered shortcuts are recognised.",
                    el(),
                ),
                icon_item(
                    p,
                    &CHECK,
                    "No content analytics",
                    "Only use approved accounts for work content.",
                    el(),
                ),
            ],
        ))
        .child(section(p, "excluded", "Excluded apps", excluded))
        .child(section(
            p,
            "reset",
            "",
            [item(
                p,
                "Reset preferences",
                "Restores shortcuts, actions and settings to their defaults.",
                danger(p, "Reset…", |s: &mut State| {
                    if s.status == "Click reset again to confirm" {
                        s.cancel();
                        s.change(|p| *p = Preferences::default());
                        s.tab = Tab::Start;
                        s.language = TextEdit::new("")
                    } else {
                        s.status = "Click reset again to confirm".into()
                    }
                }),
            )],
        ))
}
