//! What tells a piece of code from any other, wherever it lies.

use sha2::{Digest, Sha256};

use super::hex;
use super::program::{Data, Program, Step, Target, Thing};

/// Takes in what a piece of code is.
struct Print<'a> {
    program: &'a Program,
    /// Where the function is that the code belongs to.
    function: (u64, u64),
    /// What the code and its data point to, each once.
    targets: Vec<Target>,
    hash: Sha256,
}

/// The print of parts of a function, each with its start in the function and its length.
pub(super) fn print(
    program: &Program,
    function: (u64, u64),
    parts: &[(u64, u64)],
) -> Option<String> {
    let mut print = Print {
        program,
        function,
        targets: Vec::new(),
        hash: Sha256::new(),
    };
    for (from, length) in parts {
        let mut at = function.0.checked_add(*from)?;
        let to = at.checked_add(*length)?;
        while at < to {
            let step = program.step(at)?;
            at = step.next;
            print.step(step);
        }
        print.word("part ends", 0);
    }
    // It grows as the data that is taken in points to more.
    let mut next = 0;
    while let Some(target) = print.targets.get(next).copied() {
        print.target(target)?;
        next = next.checked_add(1)?;
    }
    Some(hex(&print.hash.finalize()))
}

impl Print<'_> {
    fn step(&mut self, step: Step) {
        self.hash.update(step.bytes);
        for target in step.targets {
            self.refer(target);
        }
    }

    /// Takes in which of the targets it is.
    fn refer(&mut self, target: Target) {
        let known = self.targets.iter().position(|it| *it == target);
        let place = known.unwrap_or(self.targets.len());
        if known.is_none() {
            self.targets.push(target);
        }
        self.word("target", u64::try_from(place).unwrap_or(u64::MAX));
    }

    /// Takes in what is there.
    fn target(&mut self, target: Target) -> Option<()> {
        if let Some(into) = target.within(self.function) {
            self.word("here", into);
        } else if let Some((places, rest)) = self.program.jumps(target, self.function) {
            for place in places {
                self.word("jump", place);
            }
            self.bytes("rest", &rest);
        } else {
            match self.program.thing(target)? {
                Thing::Function(name, into) => {
                    self.bytes("function", name.as_bytes());
                    self.word("into", into);
                }
                Thing::Data(data) => self.data(data),
                Thing::Zeros => self.word("zeros", 0),
                Thing::Nothing => self.word("nothing", 0),
            }
        }
        Some(())
    }

    fn data(&mut self, data: Data<'_>) {
        self.bytes("data", &data.bytes);
        for (place, name) in data.names {
            self.word("name", place);
            self.bytes("is", name.as_bytes());
        }
        for (place, target) in data.targets {
            self.word("points", place);
            self.refer(target);
        }
    }

    fn bytes(&mut self, what: &str, bytes: &[u8]) {
        self.word(what, u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        self.hash.update(bytes);
    }

    fn word(&mut self, what: &str, number: u64) {
        self.hash.update(what);
        self.hash.update(number.to_le_bytes());
    }
}
