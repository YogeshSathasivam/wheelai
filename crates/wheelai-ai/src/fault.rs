//! Why an AI couldn't do what was asked. What WheelAI does next goes by [`Why`], never by the
//! words, which are only for reading and may be reworded freely.

/// What went wrong, as far as it matters to what happens next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    SignedOut,
    /// Its key, or the address it's reached at, is missing.
    NoKey,
    KeyRefused,
    /// Its app isn't installed.
    Missing,
    /// Its app isn't the maker's own build.
    Unsigned,
    /// Its app is a release WheelAI hasn't been tested with.
    Untested,
    /// Its app is too old to use.
    Outdated,
    /// Its app didn't start.
    Launch,
    /// Its allowance is used up for now.
    Limit,
    NoCredit,
    Unreachable,
    Busy,
    /// It gave up part way, which trying again may fix.
    Unfinished,
    /// It didn't answer in time.
    Late,
    /// Its app or service did something unexpected.
    Broken,
    NoModel,
    Cancelled,
    /// The answer was the text as it stood.
    Unchanged,
    /// Anything else, a rejected answer among them.
    Other,
}
impl Why {
    pub const fn say(self, words: &'static str) -> Fault {
        Fault { why: self, words }
    }
    /// Whether the AI never answered, so the next one in the list should try: it's signed out,
    /// has no key, is out of allowance or credit, or can't be reached, or its app is gone or was
    /// updated to one that can't be used. A rejected answer is final.
    pub fn handover(self) -> bool {
        use Why::*;
        matches!(
            self,
            SignedOut
                | NoKey
                | KeyRefused
                | Missing
                | Unsigned
                | Untested
                | Launch
                | Limit
                | NoCredit
                | Unreachable
                | Busy
        )
    }
    /// Whether it's likely over within a minute.
    pub fn brief(self) -> bool {
        matches!(self, Why::Busy | Why::Unreachable)
    }
    /// Whether it may pass by itself, so it's worth trying again now and then.
    pub fn passing(self) -> bool {
        self.brief() || matches!(self, Why::Limit | Why::Unfinished | Why::Late)
    }
    /// Whether installing the maker's own app puts it right.
    pub fn installable(self) -> bool {
        matches!(self, Why::Missing | Why::Unsigned | Why::Outdated)
    }
    /// Whether the AI page is where to put it right.
    pub fn settings(self) -> bool {
        use Why::*;
        !matches!(self, Late | Cancelled | Unchanged | Other)
    }
}

/// A failure: why, and what to say about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fault {
    pub why: Why,
    pub words: &'static str,
}
pub const CANCELLED: Fault = Why::Cancelled.say("Cancelled");
pub(crate) const UNREACHED: Fault = Why::Broken.say("Cannot reach the AI");
/// For failures nothing is decided by.
impl From<&'static str> for Fault {
    fn from(words: &'static str) -> Self {
        Why::Other.say(words)
    }
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.words)
    }
}

#[cfg(test)]
mod tests {
    use super::Why::*;
    #[test]
    fn what_each_failure_leads_to() {
        // Each one's part in: handing on, passing within a minute, passing at all, being put
        // right by installing, and being put right on the AI page.
        for (whys, leads) in [
            (
                vec![SignedOut, NoKey, KeyRefused, Untested, Launch, NoCredit],
                [1, 0, 0, 0, 1],
            ),
            (vec![Missing, Unsigned], [1, 0, 0, 1, 1]),
            (vec![Outdated], [0, 0, 0, 1, 1]),
            (vec![Busy, Unreachable], [1, 1, 1, 0, 1]),
            (vec![Limit], [1, 0, 1, 0, 1]),
            (vec![Unfinished], [0, 0, 1, 0, 1]),
            (vec![Late], [0, 0, 1, 0, 0]),
            (vec![Broken, NoModel], [0, 0, 0, 0, 1]),
            (vec![Cancelled, Unchanged, Other], [0, 0, 0, 0, 0]),
        ] {
            for w in whys {
                let is = [
                    w.handover(),
                    w.brief(),
                    w.passing(),
                    w.installable(),
                    w.settings(),
                ];
                assert_eq!(is.map(u8::from), leads, "{w:?}");
            }
        }
    }
}
