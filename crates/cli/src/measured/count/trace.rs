//! What callgrind writes of a run: the code that each function ran, and whom it called.
//!
//! See <https://valgrind.org/docs/manual/cl-format.html>.

use std::collections::{BTreeMap, BTreeSet};

/// A function by the file that holds it and its symbol.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub(super) file: String,
    pub(super) symbol: String,
}

/// What one function did in a run.
#[derive(Default)]
pub(super) struct Ran {
    /// Where the instructions are that it ran.
    pub(super) at: BTreeSet<u64>,
    /// How many it ran, without the functions it called.
    pub(super) count: u64,
    pub(super) calls: BTreeMap<Place, Called>,
}

/// The calls of one function by another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Called {
    pub(super) times: u64,
    /// The instructions that ran in them, with those of all that they called.
    pub(super) count: u64,
}

/// One run, by function.
#[derive(Default)]
pub(super) struct Trace {
    pub(super) functions: BTreeMap<Place, Ran>,
}

/// The names given so far: `(3) name` gives one, and `(3)` stands for it from then on.
#[derive(Default)]
struct Names(BTreeMap<String, String>);

impl Names {
    fn read(&mut self, text: &str) -> Option<String> {
        let Some((number, name)) = text.strip_prefix('(').and_then(|it| it.split_once(')')) else {
            return Some(text.to_owned());
        };
        if !name.is_empty() {
            self.0.insert(number.to_owned(), name.trim().to_owned());
        }
        self.0.get(number).cloned()
    }
}

/// Where the reader is.
#[derive(Default)]
struct Reader {
    files: Names,
    symbols: Names,
    trace: Trace,
    file: String,
    /// The function whose lines come, taken out while they do.
    now: Option<(Place, Ran)>,
    called_file: Option<String>,
    called: Option<String>,
    /// The last address, to which the next is relative.
    at: u64,
}

impl Trace {
    /// None if it is not as callgrind writes it with `--dump-instr=yes`.
    pub(super) fn read(text: &str) -> Option<Self> {
        let mut reader = Reader::default();
        let mut lines = text.lines();
        lines.find(|line| *line == "positions: instr line")?;
        while let Some(line) = lines.next() {
            if let Some(times) = line.strip_prefix("calls=") {
                reader.call(times.split(' ').next()?.parse().ok()?, lines.next()?)?;
            } else if let Some((key, value)) = line.split_once('=') {
                reader.name(key, value)?;
            } else if !line.is_empty() && !line.contains(": ") {
                reader.count(line)?;
            }
        }
        reader.put();
        Some(reader.trace)
    }
}

impl Reader {
    fn name(&mut self, key: &str, value: &str) -> Option<()> {
        match key {
            "ob" => self.file = self.files.read(value)?,
            "cob" => self.called_file = Some(self.files.read(value)?),
            "fn" => {
                self.put();
                let symbol = function_of(self.symbols.read(value)?);
                let place = Place {
                    file: self.file.clone(),
                    symbol,
                };
                let ran = self.trace.functions.remove(&place).unwrap_or_default();
                self.now = Some((place, ran));
            }
            "cfn" => self.called = Some(function_of(self.symbols.read(value)?)),
            // Source files, which the code of the function says as well.
            _ => {}
        }
        Some(())
    }

    fn put(&mut self) {
        self.trace.functions.extend(self.now.take());
    }

    /// Reads the line after `calls=`, whose cost is that of the function called.
    fn call(&mut self, times: u64, line: &str) -> Option<()> {
        let count = self.cost(line)?.1;
        let file = self.called_file.take();
        let place = Place {
            file: file.unwrap_or_else(|| self.file.clone()),
            symbol: self.called.take()?,
        };
        let (_, ran) = self.now.as_mut()?;
        let called = ran.calls.entry(place).or_default();
        called.times = called.times.saturating_add(times);
        called.count = called.count.saturating_add(count);
        Some(())
    }

    fn count(&mut self, line: &str) -> Option<()> {
        let (at, count) = self.cost(line)?;
        let (_, ran) = self.now.as_mut()?;
        ran.at.insert(at);
        ran.count = ran.count.saturating_add(count);
        Some(())
    }

    /// Reads `+4 +1 19`: an address, a line of the source and a count.
    fn cost(&mut self, line: &str) -> Option<(u64, u64)> {
        let mut parts = line.split(' ');
        let at = self.address(parts.next()?)?;
        let count = parts.nth(1).map_or(Some(0), |count| count.parse().ok())?;
        Some((at, count))
    }

    fn address(&mut self, text: &str) -> Option<u64> {
        self.at = match (text, text.split_at_checked(1)) {
            ("*", _) => self.at,
            (_, Some(("+", by))) => self.at.checked_add(number(by)?)?,
            (_, Some(("-", by))) => self.at.checked_sub(number(by)?)?,
            _ => number(text)?,
        };
        Some(self.at)
    }
}

/// Callgrind tells the calls of a function within itself from the outermost, as `name'2`.
fn function_of(mut symbol: String) -> String {
    if let Some((name, level)) = symbol.rsplit_once('\'')
        && level.parse::<u32>().is_ok()
    {
        symbol.truncate(name.len());
    }
    symbol
}

fn number(text: &str) -> Option<u64> {
    match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Trace};

    #[test]
    fn names_and_addresses_are_told_once() {
        let text = "version: 1\npositions: instr line\nevents: Ir\nsummary: 9\n\n\
            ob=(1) /a\nfl=(1) x.c\nfn=(1) main\n0x10 1 2\n+4 +1 1\n\
            cob=(2) /lib\ncfi=(2) y.c\ncfn=(2) free\ncalls=2 0x99 7\n* 0 50\n\
            cfn=(3) help\ncalls=1 0x30 7\n+4 * 6\n\nfn=(3)\n0x30 7 4\n\nob=(2)\nfn=(2)\n0x99 7 50\n\
            totals: 9\n";
        let trace = Trace::read(text).unwrap();
        let place = |file: &str, symbol: &str| Place {
            file: file.into(),
            symbol: symbol.into(),
        };
        let main = &trace.functions[&place("/a", "main")];
        assert_eq!((main.count, main.at.len()), (3, 2));
        assert_eq!(
            main.calls.keys().cloned().collect::<Vec<_>>(),
            [place("/a", "help"), place("/lib", "free")]
        );
        assert_eq!(trace.functions[&place("/lib", "free")].count, 50);
        assert!(Trace::read("positions: line\n").is_none());
    }
}
