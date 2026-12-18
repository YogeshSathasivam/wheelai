use crate::{validate_output, validate_text};
use std::time::{Duration, Instant};

pub type Check<T> = Result<T, &'static str>;

/// Implementations must compare identity, range and contents again at the write boundary.
pub trait Selection: Sized {
    fn text(&self) -> &str;
    fn current(&self) -> bool;
    fn replace(&self, value: &str) -> Check<Self>;
    /// Whether the control accepts edits; read-only selections can still be copied.
    fn writable(&self) -> bool {
        true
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
