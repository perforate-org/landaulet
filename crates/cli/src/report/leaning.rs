//! How it is put that a function leans on more than those that it calls declare.

use landaulet_core::{Case, Order, number};
use serde::{Deserialize, Serialize};

use crate::advice::leaning::{Leaning, On, Slack, Unsettled};

/// It as other programs, and the report made of what they are given, read it.
#[derive(Serialize, Deserialize)]
pub(super) struct Told {
    pub(super) callee: String,
    verdict: Verdict,
    /// What the function declares.
    declared: String,
    /// The orders that it may have by what the function called declares.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    comes_to: Vec<String>,
    /// The functions that lead to the one called, if no input measured does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    way: Vec<String>,
    /// The same in words.
    pub(super) found: String,
    pub(super) advice: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    /// The calls cost less than is declared for them.
    Unpromised,
    /// No input measured makes the call.
    Unmeasured,
    Unclear,
}

impl Told {
    pub(super) fn of(leaning: &Leaning) -> Self {
        let Leaning {
            callee,
            declared,
            on,
        } = leaning;
        let told = |verdict, comes_to: &[Order], way: &[String], found, advice| Self {
            callee: callee.clone(),
            verdict,
            declared: declared.to_string(),
            comes_to: comes_to.iter().map(Order::to_string).collect(),
            way: way.to_vec(),
            found,
            advice,
        };
        match on {
            On::Slack {
                case,
                calls,
                comes_to,
                whose,
            } => {
                let orders: Vec<_> = comes_to.iter().map(Order::to_string).collect();
                let orders = orders.join(" or ");
                let found = format!(
                    "ON MORE THAN {callee} DECLARES: {} would come to {orders}{}, not {declared}, if each cost what it may",
                    calls_of(*calls),
                    in_case(*case)
                );
                let advice = match whose {
                    Slack::Everywhere => format!(
                        "{callee} is measured to grow slower than it declares: declare that there, or {orders} here"
                    ),
                    Slack::Here => format!(
                        "{callee} costs less on what it is given here than on its own inputs: declare there what that depends on, or {orders} here"
                    ),
                };
                told(Verdict::Unpromised, comes_to, &[], found, advice)
            }
            On::Unsettled { case, calls, why } => {
                let found = format!(
                    "the measurements do not tell whether {}{} would come to more than {declared} if each cost what {callee} declares",
                    calls_of(*calls),
                    in_case(*case)
                );
                let advice = match why {
                    Unsettled::Sizes => format!(
                        "what {callee} is given does not tell its sizes: an optimized program with debug information may"
                    ),
                    Unsettled::Formula => "measure it at more sizes".to_owned(),
                };
                told(Verdict::Unclear, &[], &[], found, advice)
            }
            On::Absence { comes_to, way } => {
                let found = format!(
                    "ON NOT CALLING {callee}: no input measured makes it, but its code can, and one call with all of the input may cost {comes_to}, not {declared}"
                );
                let advice = format!(
                    "measure an input that does so, or see that there is none: it is called by way of {}",
                    way.join(", ")
                );
                let comes_to = std::slice::from_ref(comes_to);
                told(Verdict::Unmeasured, comes_to, way, found, advice)
            }
        }
    }

    /// What was found, and what to do about it.
    pub(super) fn lines(self) -> [String; 2] {
        [self.found, self.advice]
    }
}

fn calls_of(calls: f64) -> String {
    if calls > 1.0 {
        format!("up to {} calls", number(calls))
    } else {
        "one call".to_owned()
    }
}

const fn in_case(case: Case) -> &'static str {
    match case {
        Case::Worst => " in the worst case",
        Case::Average | Case::Amortized => "",
    }
}
