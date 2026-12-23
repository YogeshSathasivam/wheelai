//! The note one run of WheelAI leaves for the next as it restarts, so it comes back as it was:
//! paused or not, with its window closed or not, and on which update.
use super::files::{WriteError, read_versioned, write_atomic};
use serde::{Deserialize, Serialize};
use std::path::Path;

const VERSION: u8 = 1;
/// A restart takes seconds, and an update installing on Windows a minute or two. Past this, in
/// seconds, someone opened WheelAI themselves.
const FRESH: u64 = 600;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Handover {
    version: u8,
    /// When WheelAI restarted, in seconds since 1970.
    pub at: u64,
    #[serde(default)]
    pub paused: bool,
    /// Whether the window was closed.
    #[serde(default)]
    pub closed: bool,
    /// The version it restarted into, when there was an update.
    #[serde(default)]
    pub update: Option<String>,
}
impl Handover {
    pub fn new(at: u64, paused: bool, closed: bool, update: Option<String>) -> Self {
        Self {
            version: VERSION,
            at,
            paused,
            closed,
            update,
        }
    }
    /// The note at `path`. One that's missing, damaged or from a newer WheelAI says nothing.
    pub fn load(path: &Path) -> Option<Self> {
        read_versioned(path, VERSION).ok().flatten()
    }
    pub fn save(&self, path: &Path) -> Result<(), WriteError> {
        let data = serde_json::to_vec(self).map_err(|_| WriteError::Write)?;
        write_atomic(path, &data)
    }
    /// Whether the restart it was left for is the one that opened WheelAI at `now`.
    pub fn fresh(&self, now: u64) -> bool {
        now.checked_sub(self.at).is_some_and(|age| age <= FRESH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_note_survives_the_restart_and_goes_stale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("restart.json");
        assert_eq!(Handover::load(&path), None);
        let note = Handover::new(1000, true, true, Some("2.1.0".into()));
        note.save(&path).unwrap();
        assert_eq!(Handover::load(&path), Some(note.clone()));
        assert!(note.fresh(1000) && note.fresh(1600));
        assert!(!note.fresh(1601), "too long ago");
        assert!(!note.fresh(999), "from the future");
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Handover::load(&path), None);
    }
}
