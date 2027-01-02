//! How much was lent where a pointer points, which a program in C does not say.
//!
//! The allocator of glibc keeps it in the word before, and in the word behind it whether what was lent
//! is still in use. An address that this is not so for is none that it gave out.

use std::ops::Range;

use super::process::Process;

/// What a word of the allocator holds besides a size, which is always a multiple of 16.
const FLAGS: u64 = 0xf;
/// The one before is in use.
const USED: u64 = 1;
/// It lies by itself, outside the heap.
const APART: u64 = 2;
const WORD: u64 = 8;
const STEP: u64 = 16;
/// The least that it takes for anything, with its own word.
const LEAST: u64 = 32;
const PAGE: u64 = 4096;

/// The part of a process that small things are lent from.
pub(super) struct Heap(Option<Range<u64>>);

/// What was lent at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lent {
    /// How many bytes may be used: those asked for, and what was left over.
    pub(super) room: u64,
    from: Source,
}

/// Where it was taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Heap,
    /// From the system, for this alone.
    System,
}

/// How what was lent goes with what was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fit {
    Exact,
    /// What would have been too small to lend to anybody else was left with it.
    Loose,
}

impl Fit {
    /// The likelier one first.
    pub(super) const BOTH: [Self; 2] = [Self::Exact, Self::Loose];
}

impl Heap {
    pub(super) fn of(process: &Process) -> Self {
        Self(process.mapped(|name| name == "[heap]"))
    }

    /// What starts at an address. None if nothing that was lent does.
    pub(super) fn lent(&self, process: &Process, at: u64) -> Option<Lent> {
        if !at.is_multiple_of(STEP) {
            return None;
        }
        let word = process.word(at.checked_sub(WORD)?)?;
        let (size, flags) = (word & !FLAGS, word & FLAGS);
        let start = at.checked_sub(STEP)?;
        if flags == APART {
            let is_whole = start.is_multiple_of(PAGE) && size.is_multiple_of(PAGE) && size > 0;
            let room = size.checked_sub(STEP).filter(|_| is_whole)?;
            let from = Source::System;
            return Some(Lent { room, from });
        }
        let end = start.checked_add(size)?;
        let heap = self.0.as_ref()?;
        let is_within = heap.contains(&start) && heap.contains(&end.checked_add(WORD)?);
        if !is_within || size < LEAST || flags & !USED != 0 {
            return None;
        }
        let is_used = process.word(end.checked_add(WORD)?)? & USED == USED;
        is_used.then_some(Lent {
            room: size.saturating_sub(WORD),
            from: Source::Heap,
        })
    }
}

impl Lent {
    /// Whether it is what somebody gets who asks for so many bytes.
    pub(super) fn is_for(self, bytes: u64, fit: Fit) -> bool {
        let room = |more: u64, step: u64| {
            let whole = bytes.checked_add(more)?.checked_next_multiple_of(step)?;
            Some(whole.max(LEAST).saturating_sub(more))
        };
        if self.from == Source::System {
            return room(STEP, PAGE) == Some(self.room);
        }
        let more = match fit {
            Fit::Exact => 0,
            Fit::Loose => STEP,
        };
        room(WORD, STEP).is_some_and(|it| self.room == it.saturating_add(more))
    }
}

#[cfg(test)]
mod tests {
    use super::{Fit, Lent, Source};

    #[test]
    fn what_was_asked_for_is_told_by_what_was_lent() {
        let lent = |room| Lent {
            room,
            from: Source::Heap,
        };
        let exact = |room, bytes| lent(room).is_for(bytes, Fit::Exact);
        assert!(exact(24, 1) && exact(24, 24) && !exact(24, 25));
        assert!(exact(136, 128) && exact(136, 136));
        assert!(!exact(136, 120) && !exact(136, 137));
        assert!(lent(56).is_for(40, Fit::Loose) && !exact(56, 40));
        let apart = Lent {
            room: 2 * 4096 - 16,
            from: Source::System,
        };
        let is_for = |bytes| apart.is_for(bytes, Fit::Exact);
        assert!(is_for(4096) && !is_for(4080) && !is_for(8192));
    }
}
