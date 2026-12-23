use crate::{Edit, Rich, validate_output, validate_text};
use std::time::{Duration, Instant};

pub type Check<T> = Result<T, &'static str>;

/// The app a selection came from: the id Settings ▸ Never use in keeps (a bundle ID, package
/// family or executable name) and the name people see. Nothing about the field or its window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub name: String,
}
impl Source {
    /// The app's id and name, made safe to keep: an id that isn't plain printable ASCII is
    /// dropped, and the name loses control characters and is cut at 80 characters.
    pub fn new(id: &str, name: &str) -> Self {
        let id = id.trim();
        let ok = !id.is_empty()
            && id.len() <= 255
            && id.chars().all(|c| c.is_ascii_graphic() || c == ' ');
        let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
        let name = name.trim();
        Self {
            id: if ok { id.into() } else { String::new() },
            name: if name.is_empty() {
                id.into()
            } else {
                name.into()
            },
        }
    }
}

/// Implementations must compare identity, range and contents again at the write boundary.
pub trait Selection: Sized {
    fn text(&self) -> &str;
    fn current(&self) -> bool;
    /// Puts `value` in place of the selection and returns the selection holding it, as the app
    /// now shows it.
    fn replace(&self, value: &Edit) -> Check<Self>;
    /// Puts the original back, with its formatting when [`Selection::rich`] copied it.
    fn restore(&self, original: &str) -> Check<Self> {
        self.replace(&original.into())
    }
    /// The selection with its formatting, through the app's own Copy. `None` when it has none,
    /// or it can't be read safely: the words are then all there is to rewrite.
    fn rich(&mut self) -> Option<Rich> {
        None
    }
    /// Whether the control accepts edits; read-only selections can still be copied.
    fn writable(&self) -> bool {
        true
    }
    /// The app the selection is in, when the platform knows it.
    fn source(&self) -> Option<&Source> {
        None
    }
}

/// The longest an edit may take from the choice of an action to its answer: two tries of the
/// slowest AI, each with its app's start-up. Every AI has a shorter limit of its own, so this only
/// stops an answer nobody is waiting for any more.
const LIMIT: Duration = Duration::from_secs(180);

pub struct Transaction<S> {
    target: S,
    /// When the action was chosen, or the selection read until then.
    started: Instant,
    /// The formatted original's words, line by line. Some apps run a list's items together when
    /// a selection is read, which joins an address to the next item's number.
    lines: Option<String>,
    /// It holds a picture, table or other object that couldn't be copied, so nothing can go in
    /// its place without losing it.
    stuck: bool,
}
pub struct Undo<S> {
    target: S,
    original: String,
    expiry: Instant,
}
impl<S: Selection> Transaction<S> {
    pub fn begin(target: S) -> Check<Self> {
        validate_text(target.text())?;
        if !target.current() {
            return Err("Selection changed");
        }
        Ok(Self {
            target,
            started: Instant::now(),
            lines: None,
            stuck: false,
        })
    }
    /// An action was chosen: its time starts now, however long choosing took.
    pub fn choose(&mut self) {
        self.started = Instant::now()
    }
    /// Whether the answer took too long to go in.
    pub fn late(&self) -> bool {
        self.started.elapsed() >= LIMIT
    }
    /// Whether the selection is still as it was read.
    pub fn current(&self) -> bool {
        self.target.current()
    }
    pub fn text(&self) -> &str {
        self.target.text()
    }
    /// The selection's formatting, when it has any that an edit should keep. Asks the app, so
    /// only once someone has chosen an action.
    pub fn rich(&mut self) -> Option<Rich> {
        if !self.writable() {
            return None;
        }
        let rich = self.target.rich();
        self.stuck = rich.is_none() && self.text().contains(crate::rich::OBJECT);
        self.lines = rich.as_ref().map(|r| r.text().into());
        rich
    }
    pub fn writable(&self) -> bool {
        !self.stuck && self.target.writable()
    }
    pub fn source(&self) -> Option<&Source> {
        self.target.source().filter(|s| !s.id.is_empty())
    }
    pub fn apply(self, result: &Edit, seconds: u64) -> Check<Undo<S>> {
        let before = self.lines.as_deref().unwrap_or(self.text());
        validate_output(before, &result.text, true)?;
        if self.stuck {
            return Err("This has something WheelAI can't put back");
        }
        if self.late() {
            return Err("Took too long. Original kept.");
        }
        if !self.current() {
            return Err("Selection changed");
        }
        let original = self.text().to_string();
        let target = self.target.replace(result)?;
        Ok(Undo {
            target,
            original,
            expiry: Instant::now() + Duration::from_secs(seconds.min(30)),
        })
    }
}
impl<S: Selection> Undo<S> {
    pub fn expired(&self) -> bool {
        Instant::now() >= self.expiry
    }
    pub fn recovery(&self) -> Option<&str> {
        (!self.expired()).then_some(&self.original)
    }
    pub fn restore(self) -> Check<()> {
        if self.expired() || !self.target.current() {
            return Err("Undo is no longer safe");
        }
        self.target.restore(&self.original).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Still;
    impl Selection for Still {
        fn text(&self) -> &str {
            "Hello Paul"
        }
        fn current(&self) -> bool {
            true
        }
        fn replace(&self, _: &Edit) -> Check<Self> {
            Ok(Self)
        }
    }
    fn after(seconds: u64) -> Transaction<Still> {
        let mut t = Transaction::begin(Still).unwrap();
        let ago = Duration::from_secs(seconds);
        t.started = Instant::now().checked_sub(ago).unwrap();
        t
    }
    #[test]
    fn a_slow_answer_still_goes_in() {
        // Longer than any one AI may take.
        let t = after(100);
        assert!(!t.late() && t.apply(&"Hi Paul".into(), 8).is_ok());
    }
    #[test]
    fn too_late_is_told_apart_from_changed_text() {
        let t = after(181);
        assert!(t.late() && t.current());
        let why = t.apply(&"Hi Paul".into(), 8).err();
        assert_eq!(why, Some("Took too long. Original kept."));
    }
    #[test]
    fn choosing_takes_none_of_the_time() {
        let mut t = after(181);
        t.choose();
        assert!(!t.late() && t.apply(&"Hi Paul".into(), 8).is_ok());
    }
}
