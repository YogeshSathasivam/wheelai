use crate::{validate_output, validate_text};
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
    fn replace(&self, value: &str) -> Check<Self>;
    /// Whether the control accepts edits; read-only selections can still be copied.
    fn writable(&self) -> bool {
        true
    }
    /// The app the selection is in, when the platform knows it.
    fn source(&self) -> Option<&Source> {
        None
    }
}

pub struct Transaction<S> {
    target: S,
    started: Instant,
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
        })
    }
    pub fn current(&self) -> bool {
        self.started.elapsed() < Duration::from_secs(30) && self.target.current()
    }
    pub fn text(&self) -> &str {
        self.target.text()
    }
    pub fn writable(&self) -> bool {
        self.target.writable()
    }
    pub fn source(&self) -> Option<&Source> {
        self.target.source().filter(|s| !s.id.is_empty())
    }
    pub fn apply(self, result: &str, seconds: u64) -> Check<Undo<S>> {
        validate_output(self.text(), result, true)?;
        if !self.current() {
            return Err("Selection changed or timed out");
        }
        let original = self.text().to_string();
        let target = self.target.replace(result)?;
        if target.text() != result || !target.current() {
            return Err("Edit uncertain. Check your draft.");
        }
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
        let restored = self.target.replace(&self.original)?;
        if restored.text() != self.original || !restored.current() {
            return Err("Restoration uncertain. Check your draft.");
        }
        Ok(())
    }
}
