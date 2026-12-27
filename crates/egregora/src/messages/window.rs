//! The window of each origin (`specs/003-messages` FR-006; research R2).
//!
//! What a member remembers of an origin's messages: the greatest incarnation heard, the greatest
//! sequence applied in it, and which of the [`WINDOW`] sequences up to it were applied, one bit
//! each — ESP's anti-replay window (RFC 4303 §3.4.3). [`Windows::check`] tells, changing nothing,
//! whether a message would be applied; [`Windows::mark`] applies it, and is called only after its
//! signature checked and the judge took its origin, so a forged copy under a genuine name marks
//! nothing.

use alloc::collections::BTreeMap;
use core::fmt;

use crate::contract::MemberKey;
use crate::wire::WINDOW;

/// The words of a window's bitmap.
const WORDS: usize = (WINDOW / 64) as usize;

/// Why a message is not applied, by its name alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refusal {
    /// An incarnation below the greatest heard from its origin.
    Earlier,
    /// A sequence already applied.
    Repeated,
    /// A sequence too far behind the greatest applied to be told from a repeat.
    Late,
    /// A message the member itself published, come back.
    Own,
    /// A new origin, while the group already remembers as many as it may.
    OriginsFull,
}

impl fmt::Display for Refusal {
    /// The reason, in the specification's words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::Earlier => "an earlier incarnation than its origin's latest",
            Refusal::Repeated => "a message already applied",
            Refusal::Late => "a message too far behind its origin's latest to be told from a repeat",
            Refusal::Own => "a message of the member itself",
            Refusal::OriginsFull => "a new origin, past the bound of origins",
        })
    }
}

/// Moves a bitmap's marks `by` places as its top moves up: mark `d` stands for the sequence
/// `top − d`, so each mark moves with its sequence, and those that fall out are dropped.
fn shift(seen: &mut [u64; WORDS], by: u64) {
    if by >= WINDOW {
        *seen = [0; WORDS];
        return;
    }
    let words = (by / 64) as usize;
    let bits = (by % 64) as u32;
    // From the last word down, each built from words below it, not yet rewritten.
    for index in (0..WORDS).rev() {
        let whole = index.checked_sub(words).map_or(0, |from| seen[from] << bits);
        let carried = match index.checked_sub(words + 1) {
            Some(from) if bits > 0 => seen[from] >> (64 - bits),
            _ => 0,
        };
        seen[index] = whole | carried;
    }
}

/// One origin's window.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Window {
    /// The greatest incarnation heard.
    incarnation: u64,
    /// The greatest sequence applied in it.
    top: u64,
    /// Bit `d % 64` of word `d / 64` says whether the sequence `top − d` was applied.
    seen: [u64; WORDS],
}

impl Window {
    /// The window of an origin whose first message applied is `sequence` of `incarnation`.
    fn new(incarnation: u64, sequence: u64) -> Window {
        let mut seen = [0; WORDS];
        seen[0] = 1;
        Window { incarnation, top: sequence, seen }
    }

    /// The word and bit of a sequence `behind` the top.
    fn place(behind: u64) -> (usize, u64) {
        ((behind / 64) as usize, 1 << (behind % 64))
    }

    /// What [`Window::mark`] would answer, changing nothing.
    fn check(&self, incarnation: u64, sequence: u64) -> Result<(), Refusal> {
        if incarnation < self.incarnation {
            return Err(Refusal::Earlier);
        }
        if incarnation > self.incarnation || sequence > self.top {
            return Ok(());
        }
        let behind = self.top - sequence;
        if behind >= WINDOW {
            return Err(Refusal::Late);
        }
        let (word, bit) = Window::place(behind);
        if self.seen[word] & bit != 0 {
            return Err(Refusal::Repeated);
        }
        Ok(())
    }

    /// Applies `sequence` of `incarnation`, or says why not: a greater incarnation starts the
    /// window again; a greater sequence moves the top.
    fn mark(&mut self, incarnation: u64, sequence: u64) -> Result<(), Refusal> {
        self.check(incarnation, sequence)?;
        if incarnation > self.incarnation {
            *self = Window::new(incarnation, sequence);
            return Ok(());
        }
        if sequence > self.top {
            shift(&mut self.seen, sequence - self.top);
            self.top = sequence;
            self.seen[0] |= 1;
            return Ok(());
        }
        let (word, bit) = Window::place(self.top - sequence);
        self.seen[word] |= bit;
        Ok(())
    }

    /// Whether nothing more is needed of `first..=last` of `incarnation`: every one applied, or one
    /// the window refuses anyway — an earlier incarnation, or too far behind. At most [`WORDS`]
    /// words are read, whatever the range.
    fn covers(&self, incarnation: u64, first: u64, last: u64) -> bool {
        if incarnation != self.incarnation {
            return incarnation < self.incarnation;
        }
        if last > self.top {
            return false;
        }
        let low = self.top - last;
        if low >= WINDOW {
            return true;
        }
        let high = (self.top - first).min(WINDOW - 1);
        (low / 64..=high / 64).all(|word| {
            let begin = low.max(word * 64) % 64;
            let end = high.min(word * 64 + 63) % 64;
            let mask = (u64::MAX << begin) & (u64::MAX >> (63 - end));
            self.seen[word as usize] & mask == mask
        })
    }
}

/// The windows of every origin a member heard from in one group, while it is joined: never
/// forgotten, since a forgotten window would let its messages be applied again (research R2).
pub(crate) struct Windows {
    /// The member's own key: its messages are its own, never applied again.
    own: MemberKey,
    /// The most origins remembered.
    limit: usize,
    /// Each origin's window.
    origins: BTreeMap<MemberKey, Window>,
}

impl Windows {
    /// No window yet, for the member `own`, remembering at most `limit` origins.
    pub(crate) fn new(own: MemberKey, limit: usize) -> Windows {
        Windows { own, limit, origins: BTreeMap::new() }
    }

    /// Whether `sequence` of `origin`'s `incarnation` would be applied, changing nothing — asked
    /// before a signature is checked, so what the window refuses costs no check.
    pub(crate) fn check(&self, origin: MemberKey, incarnation: u64, sequence: u64) -> Result<(), Refusal> {
        if origin == self.own {
            return Err(Refusal::Own);
        }
        match self.origins.get(&origin) {
            Some(window) => window.check(incarnation, sequence),
            None if self.origins.len() >= self.limit => Err(Refusal::OriginsFull),
            None => Ok(()),
        }
    }

    /// Applies `sequence` of `origin`'s `incarnation`, after its checks: the one place a window
    /// changes, and the one place the table grows.
    pub(crate) fn mark(&mut self, origin: MemberKey, incarnation: u64, sequence: u64) -> Result<(), Refusal> {
        self.check(origin, incarnation, sequence)?;
        match self.origins.get_mut(&origin) {
            Some(window) => window.mark(incarnation, sequence),
            None => {
                self.origins.insert(origin, Window::new(incarnation, sequence));
                Ok(())
            }
        }
    }

    /// Whether every sequence `first..=last` of `origin`'s `incarnation` needs nothing more: the
    /// member's own, applied, or refused anyway.
    pub(crate) fn covers(&self, origin: MemberKey, incarnation: u64, first: u64, last: u64) -> bool {
        if origin == self.own {
            return true;
        }
        self.origins.get(&origin).is_some_and(|window| window.covers(incarnation, first, last))
    }

    /// The greatest incarnation heard from `origin`, when any was.
    #[cfg(test)]
    pub(crate) fn incarnation(&self, origin: MemberKey) -> Option<u64> {
        self.origins.get(&origin).map(|window| window.incarnation)
    }

    /// How many origins are remembered.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.origins.len()
    }
}

#[cfg(test)]
mod tests;
