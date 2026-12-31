//! How it is put where a function goes another way.

use landaulet_core::number;
use serde::{Deserialize, Serialize};

use crate::advice::switch::better::{Basis, Better};
use crate::advice::switch::{Place, Switch};

/// A switch as other programs, and the report made of what they are given, read it.
#[derive(Serialize, Deserialize)]
pub(super) struct Told {
    size: String,
    /// The largest input that still goes the first way.
    after: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    constant: Option<String>,
    verdict: Verdict,
    /// The largest input that should, as far as that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    better_after: Option<f64>,
    /// How much less the other way costs right at the switch, as a share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saves: Option<f64>,
    /// The same in words.
    pub(super) found: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) advice: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Verdict {
    InPlace,
    TooLate,
    TooEarly,
}

impl Told {
    pub(super) fn of(switch: &Switch) -> Self {
        let goes = goes(switch);
        let (verdict, better, found) = match &switch.place {
            Place::Right => (
                Verdict::InPlace,
                None,
                format!("{goes}, where both cost about the same"),
            ),
            Place::Late(better) => (
                Verdict::TooLate,
                Some(better),
                format!("SWITCHES TOO LATE: {goes}, {}", late(switch, better)),
            ),
            Place::Early(better) => (
                Verdict::TooEarly,
                Some(better),
                format!("SWITCHES TOO EARLY: {goes}, {}", early(switch, better)),
            ),
        };
        Self {
            size: switch.size.clone(),
            after: switch.after,
            constant: switch.constant.as_ref().map(|it| it.name.clone()),
            verdict,
            better_after: switch.place.last(),
            saves: better.map(|it| it.saves),
            found,
            advice: better
                .map(|it| format!("{}, by the instructions alone", advice(switch, it, verdict))),
        }
    }

    /// What was found, and what to do about it.
    pub(super) fn lines(self) -> impl Iterator<Item = String> {
        [self.found].into_iter().chain(self.advice)
    }

    pub(super) fn is_in_place(&self) -> bool {
        self.verdict == Verdict::InPlace
    }
}

/// `goes from T_scan(n) to T_halve(n) after n = 48`.
fn goes(switch: &Switch) -> String {
    let after = at(switch, switch.after);
    let constant = switch.constant.as_ref();
    let constant = constant.map_or_else(String::new, |it| format!(" ({})", it.name));
    match &switch.ways {
        Some([first, second]) => format!("goes from {first} to {second} after {after}{constant}"),
        None => format!("goes another way after {after}{constant}"),
    }
}

fn late(switch: &Switch, better: &Better) -> String {
    let (until, last) = (at(switch, better.until), at(switch, switch.after));
    let less = less(better);
    match better.basis {
        Basis::Measured => format!("which would cost less from {until} on, {less} at {last}"),
        Basis::Followed => {
            let next = at(switch, switch.after + 1.0);
            format!("and {next} then costs less than all from {until} on, {less} than {last}")
        }
    }
}

fn early(switch: &Switch, better: &Better) -> String {
    let (until, next) = (at(switch, better.until), at(switch, switch.after + 1.0));
    let less = less(better);
    match better.basis {
        Basis::Measured => format!("though the first costs less up to {until}, {less} at {next}"),
        Basis::Followed => format!(
            "though the first, if it goes on as measured, costs less up to {until}, {less} at {next}"
        ),
    }
}

fn advice(switch: &Switch, better: &Better, verdict: Verdict) -> String {
    let Some(last) = switch.place.last() else {
        let which = if verdict == Verdict::TooLate {
            "first"
        } else {
            "second"
        };
        return format!("the {which} way is not needed on any input measured there");
    };
    let constant = switch.constant.as_ref();
    let constant = constant.and_then(|it| Some((&it.name, it.better?)));
    let place = match constant {
        Some((name, better)) => format!("{name} = {} would do better", number(better)),
        None => format!("switch after {}", at(switch, last)),
    };
    match (better.basis, verdict) {
        (Basis::Measured, _) => place,
        (Basis::Followed, Verdict::TooLate) => {
            format!("{place}, or below, if a smaller input can go the second way too")
        }
        (Basis::Followed, Verdict::TooEarly | Verdict::InPlace) => {
            format!("{place}, if a larger input can go the first way too")
        }
    }
}

fn at(switch: &Switch, size: f64) -> String {
    format!("{} = {}", switch.size, number(size))
}

fn less(better: &Better) -> String {
    format!("{:.0}% less", better.saves * 100.0)
}
