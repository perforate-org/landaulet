//! How it is put what a function does with its secrets.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::measured::count::followed::path::Shows;
use crate::measured::native::SHOWS;
use crate::measured::native::{By, Line};
use crate::measured::tried::secret::{Call, Found, Given, Leak, Secrecy, Why};

/// The most numbers of a secret to show.
const SHOWN: usize = 16;
/// The most places to tell of in words.
const PLACES: usize = 4;

/// The result as other programs, and the report made of what they are given, read it.
#[derive(Serialize, Deserialize)]
pub(super) struct Told {
    secret: String,
    verdict: Verdict,
    /// How many others were tried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tried: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    example: Option<Example>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    places: Vec<Place>,
    /// The same in words.
    found: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    details: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    Leaks,
    /// Nothing was found.
    Holds,
    Unchecked,
    /// There is no such input.
    Unknown,
}

/// Two inputs of these sizes that differ in the secret alone.
#[derive(Serialize, Deserialize)]
struct Example {
    sizes: BTreeMap<String, f64>,
    two: [With; 2],
}

#[derive(Serialize, Deserialize)]
struct With {
    /// As text: they may be larger than what other programs take for a number.
    secret: BTreeMap<String, Vec<String>>,
    instructions: usize,
}

#[derive(Serialize, Deserialize)]
struct Place {
    shows: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
}

impl Told {
    pub(super) fn of(kept: &Secrecy) -> Self {
        let secret = &kept.secret;
        let told = |verdict, found| Self {
            secret: secret.clone(),
            verdict,
            tried: None,
            example: None,
            places: Vec::new(),
            found,
            details: Vec::new(),
        };
        match &kept.found {
            Found::Same { tried } => Self {
                tried: Some(*tried),
                ..told(
                    Verdict::Holds,
                    format!("does the same on {tried} inputs that differ in {secret} alone"),
                )
            },
            Found::Leaks(leak) => Self {
                example: Some(example(leak)),
                places: leak.places.iter().map(place).collect(),
                details: details(leak),
                ..told(Verdict::Leaks, leaks(secret, leak))
            },
            Found::Unchecked(why) => {
                let verdict = match why {
                    Why::Unknown(_) => Verdict::Unknown,
                    Why::Unseen | Why::Alone | Why::Restless | Why::Long | Why::Fails => {
                        Verdict::Unchecked
                    }
                };
                told(verdict, unchecked(secret, why))
            }
        }
    }

    /// What was found, and where.
    pub(super) fn lines(&self) -> Vec<String> {
        let found = [&self.found].into_iter();
        found.chain(&self.details).cloned().collect()
    }

    /// How much it matters in SARIF. None if nothing was found.
    pub(super) const fn level(&self) -> Option<&'static str> {
        match self.verdict {
            Verdict::Leaks | Verdict::Unknown => Some("error"),
            Verdict::Unchecked => Some("warning"),
            Verdict::Holds => None,
        }
    }
}

fn unchecked(secret: &str, why: &Why) -> String {
    let not_checked = format!("not checked whether it keeps {secret}");
    let why = match why {
        Why::Unknown(names) => {
            return format!(
                "NO INPUT IS {secret}: name one of {}, or a parameter of a function that the \
                 compiler does not put into its callers, as with #[inline(never)] in Rust and \
                 __attribute__((noinline)) in C and C++",
                names.join(", ")
            );
        }
        Why::Unseen => {
            return format!("{not_checked}: that takes {SHOWS}, whose input has a type of its own");
        }
        Why::Alone => "there is no other value to put in its place",
        Why::Restless => "it does not do the same twice on the same input",
        Why::Long => "a call takes too many instructions, so measure smaller inputs too",
        Why::Fails => "it fails on all other values",
    };
    format!("{not_checked}: {why}")
}

fn leaks(secret: &str, leak: &Leak) -> String {
    let mut shows: Vec<_> = leak.places.iter().map(|(shows, _)| *shows).collect();
    shows.sort_unstable();
    shows.dedup();
    let shows: Vec<_> = shows.into_iter().map(shown).collect();
    format!("GIVES {secret} AWAY by {}", shows.join(" and by "))
}

const fn shown(shows: Shows) -> &'static str {
    match shows {
        Shows::Way => "which way it goes",
        Shows::Place => "where in memory it reads or writes",
        Shows::Division => "what it divides",
    }
}

fn details(leak: &Leak) -> Vec<String> {
    let mut lines: Vec<(&Line, Vec<&str>)> = Vec::new();
    for (shows, line) in &leak.places {
        let Some(line) = line else { continue };
        let shows = shown(*shows);
        match lines.iter_mut().find(|(known, _)| *known == line) {
            Some((_, known)) => known.push(shows),
            None => lines.push((line, vec![shows])),
        }
    }
    let more = lines.len().saturating_sub(PLACES);
    let mut told: Vec<_> = lines
        .iter()
        .take(PLACES)
        .map(|(line, shows)| {
            let called = match line.by {
                By::Itself => "",
                By::Called => ", in what is called there",
            };
            format!(
                "{}:{}{called}: {}",
                line.file,
                line.number,
                shows.join(", ")
            )
        })
        .collect();
    if more > 0 {
        told.push(format!("and {more} lines more"));
    }
    let [one, other] = &leak.two;
    let (first, second) = (one.instructions, other.instructions);
    let takes = if first == second {
        format!("{first} instructions with both")
    } else {
        format!("{first} instructions and {second}")
    };
    told.push(format!("{takes} at {}, where", leak.sizes));
    told.extend(
        one.secret
            .iter()
            .zip(&other.secret)
            .filter(|(one, other)| one.numbers != other.numbers)
            .map(|(one, other)| two(one, other)),
    );
    told
}

/// How a part of two secrets differs.
fn two(one: &Given, other: &Given) -> String {
    let (name, one, other) = (&one.name, &one.numbers, &other.numbers);
    let differ = one.iter().zip(other).enumerate();
    let differ: Vec<_> = differ.filter(|(_, (a, b))| a != b).collect();
    if let ([(at, (a, b))], true) = (differ.as_slice(), one.len() > 1) {
        return format!("{name}[{at}] is {a} or {b} in {}", list(one));
    }
    format!("{name} is {} or {}", list(one), list(other))
}

fn list(numbers: &[i128]) -> String {
    if let [number] = numbers {
        return number.to_string();
    }
    let mut words: Vec<_> = numbers.iter().take(SHOWN).map(i128::to_string).collect();
    if numbers.len() > SHOWN {
        words.push("…".to_owned());
    }
    format!("[{}]", words.join(", "))
}

fn example(leak: &Leak) -> Example {
    let sizes = leak.sizes.iter();
    let text = |it: &Given| it.numbers.iter().map(i128::to_string).collect();
    let with = |call: &Call| With {
        secret: call
            .secret
            .iter()
            .map(|it| (it.name.clone(), text(it)))
            .collect(),
        instructions: call.instructions,
    };
    Example {
        sizes: sizes.map(|(name, size)| (name.to_owned(), size)).collect(),
        two: leak.two.each_ref().map(with),
    }
}

fn place((shows, line): &(Shows, Option<Line>)) -> Place {
    Place {
        shows: match shows {
            Shows::Way => "way",
            Shows::Place => "place",
            Shows::Division => "division",
        }
        .to_owned(),
        file: line.as_ref().map(|it| it.file.clone()),
        line: line.as_ref().map(|it| it.number),
    }
}

#[cfg(test)]
mod tests {
    use landaulet_core::Sizes;

    use super::{By, Call, Found, Given, Leak, Line, Secrecy, Shows, Told, Why};

    fn told(found: Found) -> Told {
        Told::of(&Secrecy {
            secret: "key".to_owned(),
            found,
        })
    }

    #[test]
    fn a_leak_is_told_with_two_secrets_and_where_it_is() {
        let call = |last, instructions| Call {
            secret: vec![Given {
                name: "input.0".to_owned(),
                numbers: vec![7, last],
            }],
            instructions,
        };
        let line = |by| Line {
            file: "src/lib.rs".to_owned(),
            number: 3,
            by,
        };
        let told = told(Found::Leaks(Leak {
            sizes: Sizes::from_iter([("n", 2.0)]),
            two: [call(0, 10), call(1, 12)],
            places: vec![
                (Shows::Place, Some(line(By::Called))),
                (Shows::Way, Some(line(By::Itself))),
                (Shows::Way, None),
            ],
        }));
        assert_eq!(
            told.lines(),
            [
                "GIVES key AWAY by which way it goes and by where in memory it reads or writes",
                "src/lib.rs:3, in what is called there: where in memory it reads or writes",
                "src/lib.rs:3: which way it goes",
                "10 instructions and 12 at n = 2, where",
                "input.0[1] is 0 or 1 in [7, 0]",
            ]
        );
        assert_eq!(told.level(), Some("error"));
    }

    #[test]
    fn what_was_not_found_out_is_no_promise_kept() {
        let same = told(Found::Same { tried: 5 });
        assert_eq!(same.level(), None);
        assert_eq!(
            same.lines(),
            ["does the same on 5 inputs that differ in key alone"]
        );
        let level = |why| told(Found::Unchecked(why)).level();
        assert_eq!(level(Why::Restless), Some("warning"));
        assert_eq!(
            level(Why::Unknown(vec!["input.0".to_owned()])),
            Some("error")
        );
    }
}
