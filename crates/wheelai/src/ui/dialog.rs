//! Dialogs: a titled surface over the dimmed window, why it failed, and its buttons.
use super::{HEADLINE, Paint, SMALL, pop};
use rune::{Color, El, col, el, row, text};

/// A dialog's surface with its title on top, for `scrim`. Escape runs `close`.
pub fn sheet(
    p: Paint,
    key: &'static str,
    title: &'static str,
    width: f32,
    close: fn(&mut crate::State),
) -> El {
    col()
        .key(key)
        .modal(true, close)
        .w(width)
        .padding(20.)
        .radius(14.)
        .fill(p.t.bg)
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
        .transition(pop())
        .child(text(title).font(HEADLINE).color(p.t.text))
}
/// A dialog, centred over the window with everything behind it dimmed.
pub fn scrim(p: Paint, sheet: El) -> El {
    el().key("scrim")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .fill(Color::BLACK.alpha(if p.dark { 0.45 } else { 0.25 }))
        .center()
        .child(sheet)
}
/// Why what a dialog was asked for didn't happen.
pub fn problem(p: Paint, words: &'static str) -> El {
    text(words)
        .font(SMALL)
        .color(p.danger)
        .role("alert")
        .label(words)
}
/// A dialog's buttons, at its right edge.
pub fn answers(cancel: El, yes: El) -> El {
    row()
        .gap(8.)
        .center_y()
        .child(el().grow(1.))
        .child(cancel)
        .child(yes)
}
