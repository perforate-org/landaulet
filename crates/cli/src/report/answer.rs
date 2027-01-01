//! How what is known of a problem is put.

use crate::advice::answer::{Answer, Better};
use crate::advice::way::{Bound, Way};

/// What to do, and when.
pub(super) fn done(way: &Way) -> String {
    let condition = way.only_if.as_ref();
    let condition = condition.map_or_else(String::new, |it| format!(", if {it}"));
    format!("{}{condition}", way.how)
}

/// Whether the cost is only expected.
pub(super) const fn bound(way: &Way) -> &'static str {
    match way.bound {
        Bound::Worst => "",
        Bound::Expected => " expected",
    }
}

/// What a loop solves that asks the same data about each of the inputs named, and the ways to do so
/// for less.
pub(super) fn how(answer: &Answer, by: &str) -> String {
    let (means, from) = (&answer.means, &answer.from);
    let instead = |Better { to, way }: &Better| {
        let (done, bound) = (done(way), bound(way));
        format!("{done} ({to}{bound} in place of {from})")
    };
    let all = |ways: &[Better]| ways.iter().map(instead).collect::<Vec<_>>().join("; or ");
    let ways = match (answer.better.as_slice(), answer.of_cases.as_slice()) {
        ([], []) => "no better way is known here".to_owned(),
        ([], of_cases) => format!(
            "no better way is known here but for some cases: {}",
            all(of_cases)
        ),
        (better, _) => all(better),
    };
    format!("given {by} as q, it {means}: {ways}")
}

/// Where the ways are shown, and what none can do.
pub(super) fn notes(answer: &Answer) -> Vec<String> {
    let ways = answer.better.iter().chain(&answer.of_cases);
    let sources = ways.filter_map(|it| it.way.source.as_ref());
    let sources = sources.map(|it| format!("see {it}"));
    sources.chain(answer.limits.iter().cloned()).collect()
}
