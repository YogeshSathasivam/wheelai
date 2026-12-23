//! Actions ▸ Your wheel: a model of the wheel beside the list of its actions, in order, which
//! you drag or move with the keys to rearrange, and remove from.
use super::*;
use crate::mascot::{Mood, angle, orbit};
use crate::reorder::{self, List, Reorder};
use crate::ui::*;
use rune::{El, TextStyle, col, el, icon, oklch, row, text};
use wheelai_core::{Check, Preferences, WHEEL_MAX};

const PLATE: f32 = 264.;
/// Orbit a little larger than its plate, as on the overlay.
const ART: f32 = 289.;
/// The places' centres: 65 units of Orbit's 200, at this size.
const RING: f32 = 94.;
const SLOT: f32 = 40.;
/// The list's width, so Remove stays near the name it removes. The model takes the rest.
const LIST: f32 = 440.;
/// The height of a row of the list, which a dragged row moves by.
const ROW: f32 = 40.;
/// The model's numbers.
const NUMBER: TextStyle = TextStyle::new(12., 500.);

/// The section: the model on the left, the list on the right.
pub fn section(s: &State, p: Paint) -> El {
    let mut wheel = s.settings.wheel.clone();
    if let Some(r) = s.reorder.filter(|r| r.list == List::Wheel) {
        r.apply(&mut wheel)
    }
    // The model's coral wedge follows a dragged row, so it shows where it would land, or the row
    // under the pointer; at rest it's on the first place, where the overlay opens.
    let pointed = || wheel.iter().position(|id| Some(id) == s.wheel_at.as_ref());
    let pick = Reorder::shown_at(s.reorder, List::Wheel)
        .or_else(pointed)
        .unwrap_or(0);
    let count = format!("{} of {WHEEL_MAX} actions", wheel.len());
    col()
        .key("wheel")
        .gap(8.)
        .child(
            row()
                .justify_between()
                .center_y()
                .child(heading(p, "Your wheel"))
                .child(note(p, count).mr(2.)),
        )
        .child(group(
            p,
            "wheel-card",
            "",
            [row()
                .padding(16.)
                .gap(16.)
                .center_y()
                .child(row().grow(1.).center().child(model(s, &wheel, pick)))
                .child(list(s, p, &wheel))],
        ))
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
            Some(id) => (action_icon(id, &own), format!("mark-{id}")),
            None if i == wheel.len() => (&PLUS, "mark-add".into()),
            None => (&SEARCH, "mark-search".into()),
        };
        let glyph = icon(glyph, 18.).color(ink);
        // The icon and its number, centred together on the wedge.
        disc = disc.child(
            row()
                .key(key)
                .gap(3.)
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
    let mut rows = col().key("on-wheel").w(LIST);
    for (at, id) in wheel.iter().enumerate() {
        let e = entry(s, p, id, (at, of), &own);
        rows = rows.child(match s.reorder {
            Some(r) if Reorder::shown_at(s.reorder, List::Wheel) == Some(at) => {
                reorder::lifted(p, e, r)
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
    rows.child(
        el().key("fixed-line")
            .h(1.)
            .mx(10.)
            .my(6.)
            .fill(p.t.separator)
            .a11y_hidden(),
    )
    .child(
        line()
            .key("fixed")
            .h(ROW)
            .pl(42.)
            .pr(10.)
            .gap(28.)
            .child(fixed(p, of, &PLUS, "Add"))
            .child(fixed(p, of + 1, &SEARCH, "Search"))
            .child(el().grow(1.))
            .child(note(p, "Always on the wheel")),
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
        tool(
            p,
            &CLOSE,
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
    let here = id.to_string();
    row()
        .key(format!("on-{id}"))
        .h(ROW)
        .px(10.)
        .gap(8.)
        .center_y()
        .radius(8.)
        .hover_fill(p.t.control_track)
        .on_hover_change(move |s: &mut State, over, tx: &mut rune::Tx| {
            s.point_at(&here, over);
            tx.animated()
        })
        .child(el().size(24., 24.).child(handle))
        .child(number(p, at))
        .child(chip(p, action_icon(id, own)))
        .child(text(name).font(MEDIUM).color(p.t.text).grow(1.).shrink())
        .child(remove)
}
/// Add or Search, at place `at`: always there, so it has no handle and no Remove.
fn fixed(p: Paint, at: usize, glyph: &'static rune::Icon, name: &str) -> El {
    line()
        .key(format!("fixed-{name}"))
        .child(number(p, at))
        .child(
            el().size(28., 28.)
                .center()
                .a11y_hidden()
                .child(icon(glyph, 15.).color(p.t.text_secondary)),
        )
        .child(text(name).font(BODY).color(p.t.text_secondary))
}
fn number(p: Paint, at: usize) -> El {
    text((at + 1).to_string())
        .font(KEY)
        .color(p.t.text_secondary)
        .w(14.)
        .a11y_hidden()
}

impl State {
    /// Turns the model to action `id` while the pointer is over its row.
    pub(crate) fn point_at(&mut self, id: &str, over: bool) {
        if over {
            self.wheel_at = Some(id.into())
        } else if self.wheel_at.as_deref() == Some(id) {
            self.wheel_at = None
        }
    }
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
        let step = reorder::follow(&mut self.reorder, List::Wheel, at, &vec![ROW; of], d);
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
