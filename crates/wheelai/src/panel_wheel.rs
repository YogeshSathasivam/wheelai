//! The wheel and its list form: the actions, then Add and Search, round Orbit or down a menu.
use crate::mascot::{Mood, angle, orbit};
use crate::panel::{Panel, glass, guide, hint};
use crate::ui::*;
use rune::{
    Color, El, Spring, SpringPair, SystemMaterial, Transition, col, el, icon, oklch, oklcha, row,
    text,
};

const DISC: f32 = 300.;
/// Orbit is drawn a little larger than the plate, so its wedges reach near the rim.
const ART: f32 = 330.;
/// The wedges' centres: 65 units of Orbit's 200, at this size.
const RADIUS: f32 = 107.;
const SLOT: f32 = 52.;

/// The icon of place `i` past the actions: Add, then Search.
fn tool_icon(i: usize, panel: &Panel) -> &'static rune::Icon {
    if i == panel.actions.len() {
        &PLUS
    } else {
        &SEARCH
    }
}
/// A place's key: by number for actions, by name for Add and Search, which move as actions come
/// and go.
fn place_key(i: usize, panel: &Panel) -> String {
    let n = panel.actions.len();
    match i {
        _ if i < n => format!("slot-{i}"),
        _ if i == n => "slot-add".into(),
        _ => "slot-search".into(),
    }
}
/// Where place `i` of `n` sits, as a direction from the wheel's centre.
fn slot(i: usize, n: usize) -> (f32, f32) {
    let a = angle(i, n);
    (a.sin(), -a.cos())
}
/// The wheel is Orbit itself, on its ink plate: each wedge holds an action, the coral wedge is
/// the one picked, and Orbit's eyes follow it round.
pub(crate) fn radial(panel: &Panel, p: Paint) -> El {
    let c = DISC / 2.;
    let n = panel.places();
    let mut disc = el()
        .key("disc")
        .role("menu")
        .label("WheelAI actions")
        .size(DISC, DISC)
        .radius(c)
        .hit()
        .system_material(SystemMaterial::Popover)
        .fill(oklch(0.29, 0.042, 224.).alpha(if p.solid { 1. } else { 0.97 }))
        .border(
            1.,
            if p.solid {
                p.t.card_border
            } else {
                oklcha(1., 0., 0., 0.1)
            },
        )
        .shadow(16., 40., p.t.shadow)
        .transition(
            Transition::scale(0.86)
                .combined(Transition::opacity())
                .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
        .child(
            orbit(ART, Mood::Idle)
                .bare()
                .bloom()
                .turn(panel.turn)
                .wedges(n)
                .gaze(angle(panel.at, n))
                .nudge(panel.at)
                .el()
                .key("orbit")
                .absolute(c - ART / 2., c - ART / 2.)
                .a11y_hidden(),
        );
    let ink = oklch(0.29, 0.042, 224.);
    for i in 0..n {
        let (x, y) = slot(i, n);
        let on = panel.at == i;
        let (name, _) = panel.place(i);
        // An action's icon flies into the busy capsule's badge once chosen. Add and Search sit
        // in a thin ring, so they read as tools rather than rewrites.
        let glyph = match panel.actions.get(i) {
            Some((id, _)) => icon(action_icon(id, &panel.own), 21.)
                .key("icon")
                .matched(format!("act-{id}")),
            None => el()
                .key("icon")
                .size(26., 26.)
                .radius(13.)
                .border(1.5, ink.alpha(0.6))
                .center()
                .child(icon(tool_icon(i, panel), 14.).color(ink)),
        };
        // The number sits beside the icon, clear of a ring.
        let beside = if i < panel.actions.len() { 13. } else { 15. };
        disc = disc.child(
            el().key(place_key(i, panel))
                .role("menuitem")
                .label(name)
                .focusable(true)
                .absolute(c + x * RADIUS - SLOT / 2., c + y * RADIUS - SLOT / 2.)
                .size(SLOT, SLOT)
                .radius(SLOT / 2.)
                .center()
                .press_scale(0.88)
                .on_hover_handler(Panel::hover(i))
                .on_press(Panel::press(i))
                .transition(
                    Transition::offset(-x * 30., -y * 30.)
                        .combined(Transition::opacity())
                        .combined(Transition::scale(0.4))
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                )
                .enter_delay(0.06 + 0.022 * i as f32)
                .child(
                    glyph
                        .color(ink)
                        .scale(if on { 1.16 } else { 1. })
                        .scale_motion(Spring::new(0.3, 0.3)),
                )
                .child(
                    // Its number, beside the icon, so a pick by key needs no pointer.
                    text((i + 1).to_string())
                        .key("num")
                        .font(KEY)
                        .color(ink.alpha(0.75))
                        .absolute(SLOT / 2. + beside, SLOT / 2. - 7.)
                        .a11y_hidden(),
                ),
        );
    }
    let (name, blurb) = panel.place(panel.at);
    // The picked action's name and what it does, on a tag under the wheel, so the pointer stays
    // at its centre.
    let tag = glass(p, col())
        .key("tag")
        .px(16.)
        .py(6.)
        .gap(1.)
        .radius(14.)
        .items_center()
        .transition(
            Transition::offset(0., -10.)
                .combined(Transition::opacity())
                .springs(SpringPair::new(ARRIVE, LEAVE)),
        )
        .enter_delay(0.12)
        .child(
            text(name.clone())
                .key(format!("name-{name}"))
                .font(MEDIUM)
                .color(p.t.text)
                .max_w(220.)
                .truncate()
                .transition(
                    Transition::offset(0., 5.)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                ),
        );
    let tag = if blurb.is_empty() {
        tag
    } else {
        tag.child(
            text(blurb.clone())
                .key(format!("blurb-{name}"))
                .font(SMALL)
                .color(p.t.text_secondary)
                .max_w(240.)
                .truncate()
                .transition(
                    Transition::offset(0., 4.)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(ARRIVE, LEAVE)),
                )
                .enter_delay(0.03),
        )
    };
    el().size(DISC, DISC).child(disc).child(
        row()
            .absolute(0., DISC + 12.)
            .w(DISC)
            .justify_center()
            .child(tag),
    )
}
pub(crate) fn list(panel: &Panel, p: Paint) -> El {
    let mut menu = glass(p, col())
        .key("list")
        .role("menu")
        .label("WheelAI actions")
        .w(232.)
        .padding(5.)
        .gap(1.)
        .radius(12.)
        .transition(pop())
        .child(
            row()
                .h(34.)
                .px(5.)
                .gap(9.)
                .center_y()
                .child(guide(26., std::f32::consts::PI))
                .child(hint(p, crate::os::WHEEL_HINT)),
        );
    for i in 0..panel.places() {
        let on = panel.at == i;
        let (name, _) = panel.place(i);
        let shade = if on { p.t.text } else { p.t.text_secondary };
        let glyph = match panel.actions.get(i) {
            Some((id, _)) => icon(action_icon(id, &panel.own), 15.).matched(format!("act-{id}")),
            None => icon(tool_icon(i, panel), 15.),
        };
        // A hairline between the actions and Add and Search.
        if i == panel.actions.len() {
            menu = menu.child(el().h(1.).mx(10.).my(3.).fill(p.t.card_border))
        }
        menu = menu.child(
            row()
                .key(place_key(i, panel))
                .role("menuitem")
                .label(name.clone())
                .focusable(true)
                .h(32.)
                .px(10.)
                .gap(10.)
                .radius(7.)
                .center_y()
                .fill(if on {
                    p.t.text.alpha(if p.dark { 0.12 } else { 0.07 })
                } else {
                    Color::TRANSPARENT
                })
                .on_hover_handler(Panel::hover(i))
                .on_press(Panel::press(i))
                .child(glyph.color(shade))
                .child(label(p, name).grow(1.).truncate())
                .child(
                    text((i + 1).to_string())
                        .font(KEY)
                        .color(p.t.text_secondary),
                ),
        )
    }
    menu
}
