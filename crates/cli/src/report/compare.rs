//! How it is put what became of the promises of an earlier version.

use std::fmt::Write as _;

use landaulet_core::{Order, number};
use serde::Serialize;

use crate::finding::versions::{
    Change, Changed, Comparison, Limited, Measured, Of, Presence, Standing, Unsettled, What,
};
use crate::report::write;

const VERSION: u32 = 1;

/// It as other programs read it.
#[derive(Serialize)]
struct Told {
    version: u32,
    verdict: &'static str,
    /// Each after those that may be why.
    functions: Vec<ToldOf>,
    /// How many of before there is nothing to say of.
    unchanged: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    added: Vec<String>,
    /// How many functions there are of which it was not looked at what they lean on.
    unseen: usize,
}

#[derive(Serialize)]
struct ToldOf {
    name: String,
    presence: &'static str,
    verdict: &'static str,
    changes: Vec<ToldChange>,
    /// The functions that it calls whose changes may be why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    because: Vec<String>,
}

#[derive(Serialize)]
struct ToldChange {
    kind: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    of: Vec<Of>,
    /// In words, with what to do about it.
    found: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    advice: Option<String>,
}

/// Renders a comparison as pretty-printed JSON.
pub(super) fn json(comparison: &Comparison) -> Result<String, serde_json::Error> {
    let told = Told {
        version: VERSION,
        verdict: verdict(comparison.standing()),
        functions: comparison.changed.iter().map(told_of).collect(),
        unchanged: comparison.kept,
        added: comparison.added.clone(),
        unseen: comparison.unseen,
    };
    serde_json::to_string_pretty(&told).map(|text| format!("{text}\n"))
}

fn told_of(changed: &Changed) -> ToldOf {
    let changes = changed.changes.iter().map(|change| {
        let (found, advice) = words(change);
        ToldChange {
            kind: kind(&change.what),
            of: change.of.clone(),
            found,
            advice,
        }
    });
    ToldOf {
        name: changed.name.clone(),
        presence: match changed.presence {
            Presence::Both => "both",
            Presence::Added => "added",
            Presence::Gone => "gone",
        },
        verdict: verdict(changed.standing()),
        changes: changes.collect(),
        because: changed.because.clone(),
    }
}

const fn verdict(standing: Standing) -> &'static str {
    match standing {
        Standing::Keeps => "keeps",
        Standing::Unsettled => "unsettled",
        Standing::Leans => "leans",
        Standing::Breaks => "breaks",
    }
}

const fn kind(what: &What) -> &'static str {
    match what {
        What::Weakened { .. } => "weakened",
        What::OnlyUsual => "only_usual",
        What::Exceeds { .. } => "exceeds",
        What::StillExceeds => "still_exceeds",
        What::LimitRaised { .. } => "limit_raised",
        What::LimitExceeded { .. } => "limit_exceeded",
        What::Leans(_) => "leans",
        What::Unsettled(_) => "unsettled",
        What::Grew { .. } => "grew",
        What::Strengthened { .. } => "strengthened",
    }
}

/// Renders a comparison for a person.
pub(super) fn text(comparison: &Comparison) -> String {
    let mut out = String::new();
    for changed in &comparison.changed {
        write_changed(&mut out, changed);
    }
    if !comparison.added.is_empty() {
        let added = comparison.added.join(", ");
        _ = writeln!(out, "new: {added}");
    }
    out.push_str(&counts(comparison));
    if comparison.unseen > 0 {
        _ = writeln!(
            out,
            "what {} of them lean on cannot be told: that needs an optimized program with debug \
             information on x86-64 Linux, in which the function was not put into its callers",
            comparison.unseen
        );
    }
    out
}

fn write_changed(out: &mut String, changed: &Changed) {
    let presence = match changed.presence {
        Presence::Both => "",
        Presence::Added => " (new)",
        Presence::Gone => " (gone)",
    };
    // Writing to a string does not fail.
    _ = writeln!(out, "{}{presence}", changed.name);
    for change in &changed.changes {
        let (found, advice) = words(change);
        let lines: Vec<_> = [found].into_iter().chain(advice).collect();
        write(out, label(change), &lines);
    }
    if changed.presence == Presence::Gone {
        let found = "it is not measured any more: whether it is gone or has another name \
                     cannot be told";
        write(out, "unclear", &[found.to_owned()]);
    }
    if !changed.because.is_empty() {
        let calls = changed.because.join(", ");
        write(out, "why", &[format!("it calls {calls}, see above")]);
    }
}

/// `of the functions, 1 BREAK what they promised; 3 keep what they promised`.
fn counts(comparison: &Comparison) -> String {
    let counted = |standing, presence: Option<Presence>| {
        let changed = comparison.changed.iter();
        let is = |it: &&Changed| {
            it.standing() == standing && presence.is_none_or(|presence| it.presence == presence)
        };
        changed.filter(is).count()
    };
    let kept = comparison.kept + counted(Standing::Keeps, Some(Presence::Both));
    let counts = [
        (counted(Standing::Breaks, None), "BREAK what they promised"),
        (
            counted(Standing::Leans, None),
            "LEAN on what nobody promises, and did not before",
        ),
        (counted(Standing::Unsettled, None), "cannot be told"),
        (kept, "keep what they promised"),
    ];
    let counts = counts.iter().filter(|(count, _)| *count > 0);
    let counts: Vec<_> = counts
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
    if counts.is_empty() {
        return String::new();
    }
    format!("of the functions, {}\n", counts.join("; "))
}

fn label(change: &Change) -> &'static str {
    match (&change.what, change.standing()) {
        (What::Grew { .. }, _) => "grows",
        (What::Strengthened { .. }, _) => "better",
        (What::StillExceeds, _) => "before",
        (_, Standing::Breaks) => "breaks",
        (_, Standing::Leans) => "leans",
        (_, Standing::Unsettled | Standing::Keeps) => "unclear",
    }
}

/// What was found, and what to do about it.
fn words(change: &Change) -> (String, Option<String>) {
    let of = costs(&change.of);
    match &change.what {
        What::Weakened {
            promised,
            now,
            measured,
        } => {
            let was = either(promised);
            let now = if now.is_empty() {
                "it cannot be told what it promises".to_owned()
            } else {
                format!("only {}", either(now))
            };
            let advice = match measured {
                Measured::Within => {
                    format!(
                        "it is still measured to grow no faster than {was}: promise that again, or see that no caller needs it"
                    )
                }
                Measured::Beyond | Measured::Untold => {
                    "see that no caller needs what it promised".to_owned()
                }
            };
            (
                format!("PROMISES LESS{of}: {was} before, now {now}"),
                Some(advice),
            )
        }
        What::OnlyUsual => (
            "PROMISES LESS: its mean was for any input, and now is one over the usual inputs"
                .to_owned(),
            Some("say `expected:` again if it still is for any".to_owned()),
        ),
        What::Exceeds { declared, measured } if declared.is_empty() => (
            format!(
                "WHAT IT DECLARES{of} CANNOT BE TOLD: it is measured to grow as {}",
                either(measured)
            ),
            None,
        ),
        What::Exceeds { declared, measured } if measured.is_empty() => (
            format!("GROWS FASTER than {}, as it declares{of}", either(declared)),
            None,
        ),
        What::Exceeds { declared, measured } => (
            format!(
                "GROWS FASTER than {}, as it declares{of}: {}",
                either(declared),
                either(measured)
            ),
            None,
        ),
        What::StillExceeds => (
            format!("it grows faster than it declares{of}, as it did before"),
            None,
        ),
        What::LimitRaised { what, from, to } => {
            let what = limited(*what);
            let now = to.map_or_else(
                || "nothing".to_owned(),
                |to| format!("{what} ≤ {}", number(to)),
            );
            let from = number(*from);
            (
                format!("PROMISES LESS: {what} ≤ {from} before, now {now}"),
                None,
            )
        }
        What::LimitExceeded { what, most } => {
            let (what, most) = (limited(*what), number(*most));
            (format!("MORE than {what} ≤ {most}, as it declares"), None)
        }
        What::Leans(leaning) => (leaning.found.clone(), Some(leaning.advice.clone())),
        What::Unsettled(why) => unsettled(why, &of),
        What::Grew { from, to } => (
            format!(
                "as {} now{of}, {} before: nothing promised is broken",
                either(to),
                either(from)
            ),
            None,
        ),
        What::Strengthened { from, to } => (
            format!(
                "it promises {} now{of}, {} before",
                either(to),
                either(from)
            ),
            None,
        ),
    }
}

fn unsettled(why: &Unsettled, of: &str) -> (String, Option<String>) {
    match why {
        Unsettled::Measurements(promised) => (
            format!(
                "the measurements do not tell whether it grows as {}, as it declares{of}",
                either(promised)
            ),
            Some("measure it at more sizes".to_owned()),
        ),
        Unsettled::Unmeasured => (format!("it is not measured any more{of}"), None),
        Unsettled::Incomparable { from, to } => (
            format!(
                "it promised {}{of}, and now {}: these are for other sizes or remainders, and which are the same cannot be told",
                either(from),
                either(to)
            ),
            None,
        ),
        Unsettled::LeantBefore(callee) => (
            format!(
                "it leans on what {callee} does not promise, but nobody looked at whether it did before"
            ),
            Some("measure both versions as optimized programs with debug information".to_owned()),
        ),
    }
}

const fn limited(limit: Limited) -> &'static str {
    match limit {
        Limited::Max => "the cost",
        Limited::Half => "n½",
        Limited::Fixed => "the fixed part",
    }
}

/// `O(n) or O(n²)`.
fn either(orders: &[Order]) -> String {
    let orders: Vec<_> = orders.iter().map(Order::to_string).collect();
    if orders.is_empty() {
        return "nothing known".to_owned();
    }
    orders.join(" or ")
}

/// ` on average and at worst`.
fn costs(of: &[Of]) -> String {
    let has_mean = of.iter().any(|it| matches!(it, Of::Average | Of::Expected));
    let said = of.iter().filter_map(|it| match it {
        Of::Average => Some("on average".to_owned()),
        Of::Expected => Some("as a mean for any input".to_owned()),
        Of::Worst => Some("at worst".to_owned()),
        // Nothing else is said of it unless it differs from the mean.
        Of::Amortized => (!has_mean).then(|| "in a row of calls".to_owned()),
        Of::Metric(metric) => Some(format!("in {metric}")),
    });
    let said: Vec<_> = said.collect();
    if said.is_empty() {
        return String::new();
    }
    format!(" {}", said.join(" and "))
}
