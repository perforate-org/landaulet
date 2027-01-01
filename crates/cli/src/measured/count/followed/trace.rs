//! What Valgrind tells of each instruction that a program runs, and of the memory that it reads and
//! writes.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read};
use std::ops::Range;
use std::time::Duration;

use super::path::Path;

/// How much a pipe holds, and how long to let it fill up.
const FULL: usize = 1 << 16;
const FILLING: Duration = Duration::from_micros(300);

/// Reads much at once. Valgrind writes each line by itself, and waking the reader for each would take
/// longer than all else.
struct Unhurried<R>(R);

impl<R: Read> Read for Unhurried<R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(FILLING);
        self.0.read(into)
    }
}

/// What became of the runs that one process was to do.
pub(super) enum Ended {
    /// All were followed.
    Done,
    /// It did not get to the end of this one, or that was too long.
    Within(usize),
}

/// Where a run begins and ends: where the functions start that are given the input, and those that end
/// a run, as the program says itself.
pub(super) struct Marks {
    pub(super) shows: BTreeSet<u64>,
    pub(super) ends: BTreeSet<u64>,
}

/// What an instruction wrote first, if anything.
///
/// To take one bit of a register, as `bt` does, Valgrind writes the register below the stack and reads
/// a part of that again. The processor does not, and no instruction really reads what it just wrote.
#[derive(Default)]
struct Written(Range<u64>);

impl Written {
    /// Whether it is really read or written by the instruction.
    fn is_new(&mut self, what: u8, at: u64, size: u64) -> bool {
        let end = at.saturating_add(size);
        if self.0.start <= at && end <= self.0.end {
            return false;
        }
        if what == b'S' && self.0.is_empty() {
            self.0 = at..end;
        }
        true
    }
}

/// Why no more of a run is wanted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Over {
    /// It ended.
    Ended,
    Long,
}

/// Puts together what each run did.
pub(super) struct Reader<'a, F> {
    marks: &'a Marks,
    /// Finds out how much further than it says each address of the program is, once it runs.
    find_moved: F,
    moved: u64,
    /// How the lines begin of where the input is shown. Empty until something runs.
    shown: Vec<String>,
    /// Of the run that it is in, once the input was shown.
    path: Option<Path>,
    /// How many instructions it may have.
    most: usize,
    written: Written,
}

impl<'a, F: Fn() -> u64> Reader<'a, F> {
    pub(super) fn new(marks: &'a Marks, find_moved: F) -> Self {
        Self {
            marks,
            find_moved,
            moved: 0,
            shown: Vec::new(),
            path: None,
            most: usize::MAX,
            written: Written::default(),
        }
    }

    /// Reads on for so many runs, or until it is enough, going by how many runs and lines were read.
    /// `told` is given the number of each run, and says how long the next may be, or None to stop.
    pub(super) fn read(
        &mut self,
        output: impl Read,
        runs: usize,
        is_enough: impl Fn(usize, usize) -> bool,
        mut told: impl FnMut(usize, Path) -> Option<usize>,
    ) -> std::io::Result<Ended> {
        let mut output = BufReader::with_capacity(FULL, Unhurried(output));
        let mut line = Vec::new();
        let (mut count, mut lines) = (0_usize, 0_usize);
        while count < runs && !is_enough(count, lines) {
            line.clear();
            if output.read_until(b'\n', &mut line)? == 0 {
                return Ok(Ended::Within(count));
            }
            lines = lines.saturating_add(1);
            let Some((path, over)) = self.take(&line) else {
                continue;
            };
            let (Some(most), Over::Ended) = (told(count, path), over) else {
                return Ok(Ended::Within(count));
            };
            self.most = most;
            count = count.saturating_add(1);
        }
        Ok(Ended::Done)
    }

    /// Takes a line, and gives what a run did if it is over with that.
    fn take(&mut self, line: &[u8]) -> Option<(Path, Over)> {
        if self.path.is_none() && !self.is_shown(line) {
            return None;
        }
        let (what, at, size) = event(line)?;
        if what == b'I' {
            return self.run(at, size);
        }
        if self.written.is_new(what, at, size) {
            self.path.as_mut()?.touch((what, at, size));
        }
        None
    }

    /// Takes an instruction.
    fn run(&mut self, at: u64, size: u64) -> Option<(Path, Over)> {
        self.written = Written::default();
        let own = at.wrapping_sub(self.moved);
        if self.marks.shows.contains(&own) {
            // Once before it is changed, and once after.
            self.path = Some(Path::default());
        }
        let path = self.path.as_mut()?;
        path.run(own, size);
        let over = if self.marks.ends.contains(&own) {
            Over::Ended
        } else if path.len() > self.most {
            Over::Long
        } else {
            return None;
        };
        Some((self.path.take()?, over))
    }

    /// Whether the input is shown there. Nearly all lines are of what a driver does besides, so that
    /// this is not to take long.
    fn is_shown(&mut self, line: &[u8]) -> bool {
        if !line.starts_with(b"I") {
            return false;
        }
        if self.shown.is_empty() {
            self.moved = (self.find_moved)();
            let shows = self.marks.shows.iter();
            let shown = shows.map(|at| format!("I  {:08x},", at.wrapping_add(self.moved)));
            self.shown = shown.collect();
        }
        self.shown.iter().any(|it| line.starts_with(it.as_bytes()))
    }
}

/// `I  0401f530,3`, or a place read or written in place of the `I`.
fn event(line: &[u8]) -> Option<(u8, u64, u64)> {
    let (&what, place) = line.trim_ascii().split_first()?;
    let place = place.strip_prefix(b" ")?.trim_ascii_start();
    let comma = place.iter().position(|byte| *byte == b',')?;
    let (at, size) = place.split_at_checked(comma)?;
    let size = size.strip_prefix(b",")?;
    let is_known = matches!(what, b'I' | b'L' | b'S' | b'M');
    is_known.then_some((what, number(at, 16)?, number(size, 10)?))
}

fn number(digits: &[u8], base: u32) -> Option<u64> {
    digits.iter().try_fold(0_u64, |before, digit| {
        let digit = char::from(*digit).to_digit(base)?;
        before.checked_mul(base.into())?.checked_add(digit.into())
    })
}

#[cfg(test)]
mod tests {
    use super::{Written, event};

    #[test]
    fn what_valgrind_tells_is_read() {
        assert_eq!(event(b"I  0401f530,3\n"), Some((b'I', 0x0401_f530, 3)));
        assert_eq!(event(b" S 1ffeffb8d8,8\n"), Some((b'S', 0x1f_feff_b8d8, 8)));
        assert_eq!(event(b"==12== Lackey\n"), None);
    }

    #[test]
    fn what_valgrind_does_on_its_own_is_left_out() {
        let mut bit_of_register = Written::default();
        assert!(bit_of_register.is_new(b'S', 0x100, 8));
        assert!(!bit_of_register.is_new(b'L', 0x103, 1));
        let mut copies = Written::default();
        assert!(copies.is_new(b'L', 0x103, 1));
        assert!(copies.is_new(b'S', 0x203, 1));
    }
}
