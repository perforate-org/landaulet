//! The command that has a driver run a function.

use landaulet_core::{Case, Sizes};

use crate::given::Instead;

/// What stands before the sequences to put in place of the input's own.
const WITH: &str = "with";

/// What each round does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Ready what the function is given.
    Fresh,
    /// Ready it, and call the function.
    Work,
}

/// One run of a function.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    function: String,
    case: Case,
    part: Part,
    rounds: u32,
    sizes: Sizes,
    instead: Option<Instead>,
}

/// The arguments of a run cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "expected `run <function> <average|worst|amortized> <fresh|work> <rounds> [<size>=<value> ...] [with <JSON>]`"
)]
#[non_exhaustive]
pub struct RunError;

impl Run {
    /// `rounds` rounds of a function on an input of the sizes given.
    #[must_use]
    pub fn new(function: &str, case: Case, part: Part, rounds: u32, sizes: Sizes) -> Self {
        Self {
            function: function.to_owned(),
            case,
            part,
            rounds,
            sizes,
            instead: None,
        }
    }

    /// The run on an input into which this is put each time it was readied: values for a driver that
    /// has a [`Giver`](crate::Varying::Giver), and bytes for one that has a
    /// [`Marker`](crate::Varying::Marker).
    #[must_use]
    pub fn with(self, instead: Option<Instead>) -> Self {
        Self { instead, ..self }
    }

    /// What is put into the input.
    #[must_use]
    pub fn instead(&self) -> Option<&Instead> {
        self.instead.as_ref()
    }

    /// Another number of rounds on the same input.
    #[must_use]
    pub fn again(&self, part: Part, rounds: u32) -> Self {
        Self {
            part,
            rounds,
            ..self.clone()
        }
    }

    /// The function's name.
    #[must_use]
    pub fn function(&self) -> &str {
        &self.function
    }

    /// Whether its input is a usual one or the dearest.
    #[must_use]
    pub fn case(&self) -> Case {
        self.case
    }

    /// What each round does.
    #[must_use]
    pub fn part(&self) -> Part {
        self.part
    }

    /// How many rounds to go through.
    #[must_use]
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    /// The sizes of the input.
    #[must_use]
    pub fn sizes(&self) -> &Sizes {
        &self.sizes
    }

    /// The run as the driver's arguments. The rounds always have as many digits: where the
    /// arguments lie in memory makes a small difference to what the start of a program costs.
    #[must_use]
    pub fn to_args(&self) -> Vec<String> {
        let case = match self.case {
            Case::Average => "average",
            Case::Worst => "worst",
            Case::Amortized => "amortized",
        };
        let part = match self.part {
            Part::Fresh => "fresh",
            Part::Work => "work",
        };
        let fixed = [
            "run",
            &self.function,
            case,
            part,
            &format!("{:010}", self.rounds),
        ]
        .map(str::to_owned);
        let sizes = self
            .sizes
            .iter()
            .map(|(name, size)| format!("{name}={size}"));
        let instead = self.instead.iter();
        let instead = instead.flat_map(|it| [WITH.to_owned(), serde_json::json!(it).to_string()]);
        fixed.into_iter().chain(sizes).chain(instead).collect()
    }

    /// The run that the arguments ask for.
    ///
    /// # Errors
    ///
    /// When they ask for none.
    pub fn from_args(args: &[String]) -> Result<Self, RunError> {
        let [run, function, case, part, rounds, sizes @ ..] = args else {
            return Err(RunError);
        };
        let case = match case.as_str() {
            "average" => Case::Average,
            "worst" => Case::Worst,
            "amortized" => Case::Amortized,
            _ => return Err(RunError),
        };
        let part = match part.as_str() {
            "fresh" => Part::Fresh,
            "work" => Part::Work,
            _ => return Err(RunError),
        };
        let rounds = rounds
            .parse()
            .ok()
            .filter(|_| run == "run")
            .ok_or(RunError)?;
        let (sizes, given) = match sizes {
            [sizes @ .., with, given] if with == WITH => {
                let given = serde_json::from_str(given).map_err(|_| RunError)?;
                (sizes, Some(given))
            }
            _ => (sizes, None),
        };
        let sizes = sizes.iter().map(|size| {
            let (name, value) = size.split_once('=')?;
            Some((name, value.parse().ok()?))
        });
        let sizes = sizes.collect::<Option<Sizes>>().ok_or(RunError)?;
        Ok(Self::new(function, case, part, rounds, sizes).with(given))
    }
}

#[cfg(test)]
mod tests {
    use super::{Case, Part, Run, Sizes};
    use crate::given::{Given, Instead, Values};

    #[test]
    fn a_run_reads_back() {
        let sizes = Sizes::from_iter([("y.len", 1024.0), ("hit", 0.25)]);
        for (case, part) in [
            (Case::Average, Part::Work),
            (Case::Worst, Part::Fresh),
            (Case::Amortized, Part::Work),
        ] {
            let run = Run::new("Vec::push", case, part, 64, sizes.clone());
            assert_eq!(Run::from_args(&run.to_args()), Ok(run));
        }
    }

    #[test]
    fn a_run_on_another_input_reads_back() {
        let given = Given::from_iter([
            ("xs".to_owned(), Values::Integers(vec![3, -1])),
            ("text".to_owned(), Values::Text("a = b".to_owned())),
        ]);
        let patch = (vec![8, 0], vec![0, 255, 1, 2]);
        for instead in [Instead::Values(given), Instead::Bytes(vec![patch])] {
            let sizes = Sizes::from_iter([("n", 2.0)]);
            let run = Run::new("f", Case::Average, Part::Work, 1, sizes).with(Some(instead));
            assert_eq!(Run::from_args(&run.to_args()), Ok(run));
        }
    }

    #[test]
    fn anything_else_is_no_run() {
        for line in [
            "",
            "describe",
            "run f average work",
            "run f mean work 1",
            "run f worst work 1 n",
            "go f worst work 1",
            "run f worst work 1 n=1 with xs",
        ] {
            let args: Vec<_> = line.split(' ').map(str::to_owned).collect();
            assert!(Run::from_args(&args).is_err(), "{line}");
        }
    }
}
