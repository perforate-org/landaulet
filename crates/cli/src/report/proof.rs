//! How it is put what is proved of functions.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use landaulet_core::{Math, Order};
use serde::Serialize;

use crate::finding::proof::{Closeness, Proof, Stands};
use crate::report::{cost_of, either, write};

const VERSION: u32 = 1;

/// How many functions are named that are not understood for the same reason. JSON has them all.
const SHOWN: usize = 5;

/// It as other programs read it.
#[derive(Serialize)]
struct Told<'a> {
    version: u32,
    functions: Vec<ToldOf<'a>>,
}

#[derive(Serialize)]
struct ToldOf<'a> {
    name: &'a str,
    verdict: &'static str,
    /// The most steps that it takes, as a formula.
    #[serde(skip_serializing_if = "Option::is_none")]
    bound: Option<String>,
    /// An input for which it never ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    input: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tried: Option<&'a BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    measured: Vec<String>,
    /// In words.
    found: Vec<String>,
}

/// Renders proofs as pretty-printed JSON.
pub(super) fn json(proofs: &[Proof]) -> Result<String, serde_json::Error> {
    let functions = proofs.iter().map(|proof| {
        let mut told = ToldOf {
            name: &proof.name,
            verdict: verdict(proof),
            bound: None,
            input: None,
            tried: None,
            measured: proof.measured.iter().map(Order::to_string).collect(),
            found: words(proof),
        };
        match &proof.stands {
            Stands::Proved(bound, _) => told.bound = Some(bound.to_string()),
            Stands::Endless(input) => told.input = Some(input),
            Stands::Unproved(tried) => told.tried = Some(tried),
            Stands::Unsupported(_) => {}
        }
        told
    });
    let told = Told {
        version: VERSION,
        functions: functions.collect(),
    };
    serde_json::to_string_pretty(&told).map(|text| format!("{text}\n"))
}

/// Renders proofs for a person.
pub(super) fn text(proofs: &[Proof]) -> String {
    let mut out = String::new();
    // There may be many of which there is no more to say than that, and for the same reason.
    let mut unsupported: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for proof in proofs {
        match &proof.stands {
            Stands::Unsupported(why) if proof.measured.is_empty() => {
                unsupported.entry(why).or_default().push(&proof.name);
            }
            Stands::Proved(..)
            | Stands::Endless(_)
            | Stands::Unproved(_)
            | Stands::Unsupported(_) => {
                // Writing to a string does not fail.
                _ = writeln!(out, "{}", proof.name);
                write(&mut out, verdict(proof), &words(proof));
            }
        }
    }
    for (why, names) in unsupported {
        let (shown, more) = names.split_at(names.len().min(SHOWN));
        let more = match more.len() {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        _ = writeln!(out, "not understood, {why}: {}{more}", shown.join(", "));
    }
    out.push_str(&counts(proofs));
    out
}

fn verdict(proof: &Proof) -> &'static str {
    match proof.stands {
        Stands::Proved(..) => "proved",
        Stands::Endless(_) => "endless",
        Stands::Unproved(_) | Stands::Unsupported(_) if !proof.measured.is_empty() => "measured",
        Stands::Unproved(_) => "unproved",
        Stands::Unsupported(_) => "unsupported",
    }
}

fn words(proof: &Proof) -> Vec<String> {
    let measured = either(&proof.measured);
    let found = match &proof.stands {
        Stands::Proved(bound, close) => {
            let sizes = bound.terms().flat_map(|(term, _)| term.sizes());
            let sizes: BTreeSet<_> = sizes.collect();
            let steps = cost_of(sizes.into_iter());
            let bound_told = format!(
                "{steps} ≤ {} steps for every input, which is {}",
                Math::sum(bound),
                bound.order()
            );
            return [Some(bound_told), closeness(*close, &measured)]
                .into_iter()
                .flatten()
                .collect();
        }
        Stands::Endless(input) => format!("NEVER ENDS for {input}"),
        Stands::Unproved(_) => "no bound was found for every input".to_owned(),
        Stands::Unsupported(why) => format!("no bound for every input: not understood, {why}"),
    };
    let only = (!proof.measured.is_empty()).then(|| match proof.stands {
        Stands::Endless(_) => format!("measured as {measured}, for inputs for which it ends"),
        Stands::Proved(..) | Stands::Unproved(_) | Stands::Unsupported(_) => {
            format!("only measured, as {measured}: other inputs may cost more")
        }
    });
    [Some(found), only].into_iter().flatten().collect()
}

fn closeness(close: Closeness, measured: &str) -> Option<String> {
    Some(match close {
        Closeness::Unmeasured => return None,
        Closeness::Same => format!("measured as {measured} too"),
        Closeness::Slower => format!(
            "measured as {measured}: some input may cost more than those measured, the compiler may \
             do away with steps, or the bound is not the closest"
        ),
        Closeness::Faster => {
            format!("measured as {measured}: what it does in one step costs more for larger inputs")
        }
        Closeness::Untold => {
            format!("measured as {measured}, which cannot be compared with the bound")
        }
    })
}

/// `2 proved, 1 only measured`.
fn counts(proofs: &[Proof]) -> String {
    let counts = [
        ("proved", "proved for every input"),
        ("endless", "NEVER END for some input"),
        ("measured", "only measured"),
        ("unproved", "without a proof"),
        ("unsupported", "not understood"),
    ];
    let counts = counts.iter().map(|(name, what)| {
        let count = proofs.iter().filter(|it| verdict(it) == *name).count();
        (count, what)
    });
    let counts = counts.filter(|(count, _)| *count > 0);
    let counts: Vec<_> = counts
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
    format!("of the functions, {}\n", counts.join("; "))
}
