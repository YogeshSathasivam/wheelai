//! Dragging a row of a list to a new place by its handle, or moving it with the arrow keys:
//! shared by the AI list and the wheel's actions.
use super::*;
use crate::ui::*;
use rune::{El, Tx, el, icon};

/// Which list a drag is in. Only one row is dragged at a time, anywhere in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Ais,
    Wheel,
}
/// A row being dragged: the list, where it was, where it would land and how far it moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reorder {
    pub list: List,
    pub from: usize,
    pub to: usize,
    pub dy: f32,
}
impl Reorder {
    /// The list as it would be if the row landed now.
    pub fn apply<T>(&self, items: &mut Vec<T>) {
        if self.from < items.len() {
            let item = items.remove(self.from);
            items.insert(self.to.min(items.len()), item)
        }
    }
    /// The dragged row's place in the list as shown, when the drag is in `list`.
    pub fn shown_at(this: Option<Self>, list: List) -> Option<usize> {
        this.filter(|r| r.list == list).map(|r| r.to)
    }
}
/// What a drag event did to its list.
pub struct Step {
    /// The rows made way or settled, so they should slide rather than jump.
    pub reshaped: bool,
    /// On release: the row at place `.0` lands at `.1`. `None` while dragging, and when the drag
    /// was cancelled (Esc, or the window losing the pointer) or ended where it began.
    pub landed: Option<(usize, usize)>,
}
/// Follows a drag on the handle of the row at place `at` of `of`, rows `row` points apart.
pub fn follow(
    slot: &mut Option<Reorder>,
    list: List,
    at: usize,
    of: usize,
    row: f32,
    d: &rune::Drag,
) -> Step {
    let mut step = Step {
        reshaped: false,
        landed: None,
    };
    match d.phase {
        rune::Phase::Down => {
            *slot = Some(Reorder {
                list,
                from: at,
                to: at,
                dy: 0.,
            })
        }
        rune::Phase::Move => {
            if let Some(r) = slot.as_mut().filter(|r| r.list == list) {
                let to =
                    (r.from as f32 + (d.dy / row).round()).clamp(0., of.saturating_sub(1) as f32);
                step.reshaped = to as usize != r.to;
                r.to = to as usize;
                r.dy = d.dy;
            }
        }
        rune::Phase::Up => {
            let r = slot.take().filter(|r| r.list == list);
            step.landed = r
                .filter(|r| !d.cancelled() && r.to != r.from)
                .map(|r| (r.from, r.to));
            step.reshaped = true
        }
    }
    step
}
/// The dragged row, lifted off the list: it follows the pointer while the rows it passes make
/// way, `row` points apart.
pub fn lifted(p: Paint, e: El, r: Reorder, row: f32) -> El {
    e.offset(0., r.dy - (r.to as f32 - r.from as f32) * row)
        .raise()
        .fill(p.t.card)
        .radius(10.)
        .shadow(8., 24., p.t.shadow)
}
/// A handle that drags `name`, at place `at` of `of`, to a new place, or moves it a place with
/// the up and down arrow keys. `drag` follows the drag and says whether the rows reshaped;
/// `step` moves it up (`true`) or down. Nothing shows for a list of one.
pub fn grip(
    p: Paint,
    key: String,
    name: &str,
    (at, of): (usize, usize),
    drag: impl Fn(&mut State, &rune::Drag) -> bool + 'static,
    step: impl Fn(&mut State, bool) + 'static,
) -> El {
    if of < 2 {
        return el();
    }
    el().key(key)
        .role("button")
        .label(format!(
            "Move {name}, place {} of {of}. Drag, or use the up and down arrow keys.",
            at + 1
        ))
        .help("Drag to change the order")
        .focusable(true)
        .size(24., 24.)
        .radius(6.)
        .center()
        .hover_fill(p.t.control_track)
        .focus_border(p.accent)
        .border(1., rune::Color::TRANSPARENT)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
            if drag(s, d) {
                tx.animated()
            }
        })
        .on_key(move |s: &mut State, k: &rune::KeyEvent, tx: &mut Tx| {
            let up = match k.key {
                rune::Key::Up => true,
                rune::Key::Down => false,
                _ => return false,
            };
            tx.animated();
            step(s, up);
            true
        })
        .child(icon(&GRIP, 14.).color(p.t.text_secondary).a11y_hidden())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dragged_row_lands_where_it_is_dropped() {
        let drop = |from, to| {
            let mut l = vec!['a', 'b', 'c', 'd'];
            Reorder {
                list: List::Ais,
                from,
                to,
                dy: 0.,
            }
            .apply(&mut l);
            l
        };
        assert_eq!(drop(0, 2), ['b', 'c', 'a', 'd']);
        assert_eq!(drop(3, 0), ['d', 'a', 'b', 'c']);
        assert_eq!(drop(1, 9), ['a', 'c', 'd', 'b']);
        // A place past the end of a list that got shorter changes nothing.
        assert_eq!(drop(7, 0), ['a', 'b', 'c', 'd']);
    }
    #[test]
    fn a_drag_shows_only_in_its_own_list() {
        let r = Some(Reorder {
            list: List::Wheel,
            from: 1,
            to: 3,
            dy: 80.,
        });
        assert_eq!(Reorder::shown_at(r, List::Wheel), Some(3));
        assert_eq!(Reorder::shown_at(r, List::Ais), None);
        assert_eq!(Reorder::shown_at(None, List::Wheel), None);
    }
}
