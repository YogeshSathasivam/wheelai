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
    /// How far down the list `to` is from `from`: the heights of the rows between them.
    pub shift: f32,
}
/// Where the row at `from` lands once dragged `dy`, and how far that is down the list. It passes
/// a row once it's over half of that row, however tall each is.
fn landing(rows: &[f32], from: usize, dy: f32) -> (usize, f32) {
    let (mut to, mut shift) = (from, 0.);
    if dy > 0. {
        for h in rows.iter().skip(from + 1) {
            if dy < shift + h / 2. {
                break;
            }
            shift += h;
            to += 1
        }
    } else {
        for h in rows[..from.min(rows.len())].iter().rev() {
            if -dy < h / 2. - shift {
                break;
            }
            shift -= h;
            to -= 1
        }
    }
    (to, shift)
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
/// Follows a drag on the handle of the row at place `at`, given how tall each row is.
pub fn follow(
    slot: &mut Option<Reorder>,
    list: List,
    at: usize,
    rows: &[f32],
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
                shift: 0.,
            })
        }
        rune::Phase::Move => {
            if let Some(r) = slot.as_mut().filter(|r| r.list == list) {
                let (to, shift) = landing(rows, r.from, d.dy);
                step.reshaped = to != r.to;
                (r.to, r.shift, r.dy) = (to, shift, d.dy);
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
/// way.
pub fn lifted(p: Paint, e: El, r: Reorder) -> El {
    e.offset(0., r.dy - r.shift)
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
                shift: 0.,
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
    fn a_row_passes_another_at_half_its_height() {
        let even = [40.; 4];
        assert_eq!(landing(&even, 1, 19.), (1, 0.));
        assert_eq!(landing(&even, 1, 21.), (2, 40.));
        assert_eq!(landing(&even, 1, 500.), (3, 80.));
        assert_eq!(landing(&even, 1, -21.), (0, -40.));
        assert_eq!(landing(&even, 1, -500.), (0, -40.));
        // Past a tall row the dragged one stays under the pointer: offset by what it passed.
        let tall = [57., 257., 57.];
        assert_eq!(landing(&tall, 0, 100.), (0, 0.));
        assert_eq!(landing(&tall, 0, 130.), (1, 257.));
        assert_eq!(landing(&tall, 0, 290.), (2, 314.));
        assert_eq!(landing(&tall, 2, -130.), (1, -257.));
        // A list that got shorter while dragging.
        assert_eq!(landing(&[], 2, -90.), (2, 0.));
    }
    #[test]
    fn a_drag_shows_only_in_its_own_list() {
        let r = Some(Reorder {
            list: List::Wheel,
            from: 1,
            to: 3,
            dy: 80.,
            shift: 80.,
        });
        assert_eq!(Reorder::shown_at(r, List::Wheel), Some(3));
        assert_eq!(Reorder::shown_at(r, List::Ais), None);
        assert_eq!(Reorder::shown_at(None, List::Wheel), None);
    }
}
