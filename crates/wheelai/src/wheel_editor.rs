//! Actions ▸ Your wheel: a model of the wheel beside the list of its actions, in order, which
//! you drag or move with the keys to rearrange, and remove from.
use super::*;
use crate::mascot::{Mood, angle, orbit};
use crate::reorder::{self, List, Reorder};
use crate::ui::*;
use rune::{El, TextStyle, col, el, icon, oklch, row, text};
use wheelai_core::{Check, Preferences, WHEEL_MAX};

const PLATE: f32 = 188.;
/// Orbit a little larger than its plate, as on the overlay.
const ART: f32 = 206.;
/// The places' centres: 65 units of Orbit's 200, at this size.
const RING: f32 = 67.;
const SLOT: f32 = 30.;
/// The height of a row of the list, which a dragged row moves by.
const ROW: f32 = 40.;
/// The model's numbers.
const NUMBER: TextStyle = TextStyle::new(9.5, 500.);

/// The section: the model on the left, the list on the right.
pub fn section(s: &State, p: Paint) -> El {
    let mut wheel = s.settings.wheel.clone();
    if let Some(r) = s.reorder.filter(|r| r.list == List::Wheel) {
        r.apply(&mut wheel)
    }
    // The model's coral wedge follows a dragged row, so it shows where it would land; at rest
    // it rests on the first place, where the overlay opens.
    let pick = Reorder::shown_at(s.reorder, List::Wheel).unwrap_or(0);
    group(
        p,
        "wheel",
        "Your wheel",
        [row()
            .padding(18.)
            .gap(28.)
            .child(model(s, &wheel, pick))
            .child(list(s, p, &wheel))],
    )
}
/// The wheel as the overlay will show it: the actions, then Add and Search, each numbered. It
/// only shows; the list beside it changes it.
fn model(s: &State, wheel: &[String], pick: usize) -> El {
    let own = own_icons(&s.settings);
    let c = PLATE / 2.;
    let ink = oklch(0.29, 0.042, 224.);
    let n = wheel.len() + 2;
    let names: Vec<String> = wheel.iter().map(|id| s.settings.name(id)).collect();
    let mut disc = el()
        .key("disc")
        .role("img")
        .label(format!(
            "Your wheel: {}, then Add and Search",
            names.join(", ")
        ))
        .size(PLATE, PLATE)
        .radius(c)
        .fill(ink)
        .child(
            orbit(ART, Mood::Idle)
                .bare()
                .turn(angle(pick, n))
                .wedges(n)
                .gaze(angle(pick, n))
                .el()
                .absolute(c - ART / 2., c - ART / 2.)
                .a11y_hidden(),
        );
    for i in 0..n {
        let a = angle(i, n);
        let (glyph, key) = match wheel.get(i) {
            Some(id) => (
                icon(action_icon(id, &own), 14.).color(ink),
                format!("mark-{id}"),
            ),
            None => (
                el().size(18., 18.)
                    .radius(9.)
                    .border(1.2, ink.alpha(0.6))
                    .center()
                    .child(icon(if i == wheel.len() { &PLUS } else { &SEARCH }, 10.).color(ink)),
                format!("mark-{}", if i == wheel.len() { "add" } else { "search" }),
            ),
        };
        // The icon and its number, centred together on the wedge.
        disc = disc.child(
            row()
                .key(key)
                .gap(2.)
                .center_y()
                .h(SLOT)
                .absolute(
                    c + a.sin() * RING - SLOT / 2.,
                    c - a.cos() * RING - SLOT / 2.,
                )
                .w(SLOT)
                .center()
                .a11y_hidden()
                .child(glyph)
                .child(
                    text((i + 1).to_string())
                        .font(NUMBER)
                        .color(ink.alpha(0.75)),
                ),
        )
    }
    disc
}
/// The actions on the wheel in order, then the places that are always there.
fn list(s: &State, p: Paint, wheel: &[String]) -> El {
    let own = own_icons(&s.settings);
    let of = wheel.len();
    let mut rows = col().key("on-wheel").grow(1.).shrink().min_w(0.).child(
        line()
            .h(28.)
            .px(10.)
            .child(label(p, "On the wheel").grow(1.))
            .child(note(p, format!("{of} of {WHEEL_MAX}"))),
    );
    for (at, id) in wheel.iter().enumerate() {
        let e = entry(s, p, id, (at, of), &own);
        rows = rows.child(match s.reorder {
            Some(r) if Reorder::shown_at(s.reorder, List::Wheel) == Some(at) => {
                reorder::lifted(p, e, r, ROW)
            }
            _ => e,
        })
    }
    if of < WHEEL_MAX {
        rows = rows.child(
            el().key("room")
                .h(ROW - 6.)
                .my(3.)
                .mx(10.)
                .radius(8.)
                .border(1., p.t.separator)
                .center()
                .child(note(p, "Add actions from the library below")),
        )
    }
    rows.child(fixed(p, of, &PLUS, "Add an action"))
        .child(fixed(p, of + 1, &SEARCH, "Search"))
        .child(
            note(
                p,
                "Add and Search are always on the wheel, after your actions.",
            )
            .px(10.)
            .pt(4.),
        )
}
/// The action `id` at place `at` of `of`: its handle, number, icon and name, and Remove.
fn entry(s: &State, p: Paint, id: &str, (at, of): (usize, usize), own: &Own) -> El {
    let name = s.settings.name(id);
    let handle = {
        let id = id.to_string();
        reorder::grip(
            p,
            format!("grip-{id}"),
            &name,
            (at, of),
            move |s, d| s.drag_wheel(at, d),
            move |s, up| s.step_wheel(&id, up),
        )
    };
    let remove = {
        let id = id.to_string();
        quiet_tool(
            p,
            &MINUS,
            &format!("Remove {name}"),
            move |s: &mut State| s.edit_wheel(|p| p.remove_from_wheel(&id)),
        )
    };
    let remove = if of > 1 {
        remove
    } else {
        remove
            .disabled(true)
            .opacity(0.4)
            .help("The wheel needs at least one action")
    };
    row()
        .key(format!("on-{id}"))
        .h(ROW)
        .px(10.)
        .gap(8.)
        .center_y()
        .radius(8.)
        .child(el().size(24., 24.).child(handle))
        .child(number(p, at))
        .child(
            icon(action_icon(id, own), 15.)
                .color(p.accent)
                .a11y_hidden(),
        )
        .child(text(name).font(MEDIUM).color(p.t.text).grow(1.).shrink())
        .child(remove)
}
/// Add or Search, at place `at`: always there, so it has no handle and no Remove.
fn fixed(p: Paint, at: usize, glyph: &'static rune::Icon, name: &str) -> El {
    row()
        .key(format!("fixed-{name}"))
        .h(ROW)
        .px(10.)
        .gap(8.)
        .center_y()
        .child(el().size(24., 24.))
        .child(number(p, at))
        .child(icon(glyph, 15.).color(p.t.text_secondary).a11y_hidden())
        .child(text(name).font(MEDIUM).color(p.t.text_secondary).grow(1.))
}
fn number(p: Paint, at: usize) -> El {
    text((at + 1).to_string())
        .font(KEY)
        .color(p.t.text_secondary)
        .w(14.)
        .a11y_hidden()
}

impl State {
    /// Changes the wheel and saves it, or says why it can't.
    pub(crate) fn edit_wheel(&mut self, f: impl FnOnce(&mut Preferences) -> Check<()>) {
        let mut p = self.settings.clone();
        self.status = match f(&mut p).and_then(|_| self.commit(p)) {
            Ok(()) => "Saved".into(),
            Err(e) => e.into(),
        }
    }
    /// Follows a drag on the handle of the wheel's action at place `at`.
    fn drag_wheel(&mut self, at: usize, d: &rune::Drag) -> bool {
        let of = self.settings.wheel.len();
        let step = reorder::follow(&mut self.reorder, List::Wheel, at, of, ROW, d);
        if let Some((from, to)) = step.landed {
            let id = self.settings.wheel[from].clone();
            self.edit_wheel(|p| {
                p.move_on_wheel(&id, to);
                Ok(())
            })
        }
        step.reshaped
    }
    /// Moves action `id` a place up the list or down it, from the keyboard.
    pub(crate) fn step_wheel(&mut self, id: &str, up: bool) {
        let Some(at) = self.settings.wheel.iter().position(|k| k == id) else {
            return;
        };
        let to = if up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(to) = to.filter(|to| *to < self.settings.wheel.len()) {
            self.edit_wheel(|p| {
                p.move_on_wheel(id, to);
                Ok(())
            })
        }
    }
}
