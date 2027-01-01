//! How signatures are put.

use landaulet_core::number;

use crate::advice::answer::Answered;
use crate::finding::signature::{Growth, Kind, Signature};
use crate::finding::within::Within;
use crate::measured::observed::{Data, Scan, Way};
use crate::report::answer;

/// What is said of a [`Kind`] of signature, in all formats.
pub(super) struct Words {
    pub(super) label: &'static str,
    pub(super) title: &'static str,
    /// The rule in SARIF.
    pub(super) rule: &'static str,
    /// What a program that reads the result is told where there are ever more.
    pub(super) verdict: &'static str,
    /// The same for a person.
    found: &'static str,
    all: &'static str,
    needed: &'static str,
    pub(super) advice: &'static str,
}

const OVERLAP: Words = Words {
    label: "overlap",
    title: "Overlapping subproblems",
    rule: "landaulet/overlapping-subproblems",
    verdict: "overlapping",
    found: "SOLVES THE SAME AGAIN",
    all: "solutions",
    needed: "states",
    advice: "keep the result of each state; if it is kept, the key it is kept under tells apart \
             what is the same",
};

const HEADROOM: Words = Words {
    label: "headroom",
    title: "Pruning headroom",
    rule: "landaulet/pruning-headroom",
    verdict: "in_vain",
    found: "SEARCHES MOSTLY IN VAIN",
    all: "nodes",
    needed: "nodes that led to a result",
    advice: "pruning can save at most the others: look for a tighter bound, an earlier check, or an \
             order of choices that fails sooner",
};

const RESCAN: Words = Words {
    label: "rescan",
    title: "The same data gone through again",
    rule: "landaulet/repeated-scans",
    verdict: "rescanned",
    found: "GOES THROUGH THE SAME AGAIN",
    all: "elements read",
    needed: "elements held",
    advice: "keep what one pass can tell: a hash table or sorted elements, if each looks for some; \
             prefix sums, if it adds up a range; a sparse table or a segment tree, if it wants the \
             least or the most of one; the result, if it is the same each time",
};

pub(super) const fn words(kind: Kind) -> &'static Words {
    match kind {
        Kind::Overlap => &OVERLAP,
        Kind::Headroom => &HEADROOM,
        Kind::Rescan => &RESCAN,
    }
}

/// How many there are for each one needed. None if none is.
pub(super) fn times(signature: &Signature) -> Option<f64> {
    (signature.needed > 0.0).then(|| signature.all / signature.needed)
}

impl Words {
    /// `O(2^n) nodes for O(n) nodes that led to a result`.
    pub(super) fn growth(&self, all: &str, needed: &str) -> String {
        format!("{all} {} for {needed} {}", self.all, self.needed)
    }

    /// What was found, and what to do about it.
    pub(super) fn lines(&self, signature: &Signature) -> Vec<String> {
        let (all, needed, seen) = (self.all, self.needed, seen(signature));
        match &signature.growth {
            Growth::Faster(many, few) => vec![
                format!(
                    "{}: {}, {seen}",
                    self.found,
                    self.growth(&many.to_string(), &few.to_string())
                ),
                self.advice.to_owned(),
            ],
            Growth::Bounded => vec![format!(
                "the {all} grow no faster than the {needed}: {seen}"
            )],
            Growth::Unclear => vec![format!(
                "the measurements do not tell whether the {all} grow faster than the {needed}: {seen}"
            )],
            Growth::NoneNeeded => vec![format!("there are no {needed}, on any input")],
        }
    }
}

fn seen(signature: &Signature) -> String {
    let at = &signature.at;
    let tenth = |value: f64| number((value * 10.0).round() / 10.0);
    match (signature.kind, times(signature)) {
        (Kind::Overlap, Some(times)) => {
            format!("each state was solved {} times at {at}", tenth(times))
        }
        (Kind::Rescan, Some(times)) => format!("gone through {} times at {at}", tenth(times)),
        (Kind::Overlap | Kind::Headroom | Kind::Rescan, _) => {
            // Rounded down: all but a few is not all.
            let spare = ((1.0 - signature.needed / signature.all) * 1000.0).floor() / 10.0;
            format!("{}% led to none at {at}", number(spare))
        }
    }
}

/// What was found of a function called within the one measured.
pub(super) fn within(answered: &Answered, signature: &Signature) -> Vec<String> {
    let within = &answered.within;
    let mut lines = words(signature.kind).lines(signature);
    let scan = scan_of(within, signature);
    if let (Some(_), Some(how), Some(advice)) = (scan, how(answered), lines.get_mut(1)) {
        *advice = how;
    }
    if let Some(first) = lines.first_mut() {
        if scan.is_some() && answered.may_need_all() {
            let found = words(signature.kind).found;
            *first = first.replacen(found, &found.to_lowercase(), 1);
        }
        *first = format!("{}: {first}", within.function);
    }
    if scan.is_some() {
        lines.extend(notes(answered));
    }
    if signature.kind == Kind::Overlap && !within.without.is_empty() {
        let without = within.without.join(", ");
        lines.push(format!(
            "told apart by what did not change the result: {without}"
        ));
    }
    lines.extend(scan.map(|scan| match scan.data {
        Data::Same => format!("the same each time: {}", scan.input),
        Data::Changing => format!("the same each time but for a little: {}", scan.input),
    }));
    lines
}

/// What to do about something found of a function called within the one measured.
pub(super) fn advice(answered: &Answered, signature: &Signature) -> String {
    let scan = scan_of(&answered.within, signature);
    let Some(how) = scan.and_then(|_| how(answered)) else {
        return words(signature.kind).advice.to_owned();
    };
    let all: Vec<_> = [how].into_iter().chain(notes(answered)).collect();
    all.join("; ")
}

/// Where what is known of what the calls ask for is shown, and what no way to do that can do.
pub(super) fn notes(answered: &Answered) -> Vec<String> {
    answered
        .answer
        .as_ref()
        .map_or_else(Vec::new, answer::notes)
}

fn scan_of<'a>(within: &'a Within, signature: &Signature) -> Option<&'a Scan> {
    let scanned = within.scanned.as_ref();
    scanned.filter(|_| signature.kind == Kind::Rescan)
}

/// What the data could be kept as, in a word for other programs, "problem" if what the calls ask is
/// a well-known one. None if nothing is known of them.
pub(super) fn way_str(answered: &Answered) -> Option<&'static str> {
    let scan = answered.within.scanned.as_ref()?;
    Some(match scan.way.as_ref()? {
        Way::Kept => "keep",
        Way::Table(_) => "table",
        Way::Sorted(_) => "sort",
        Way::Ranges(_) => "ranges",
        Way::More(..) if answered.answer.is_some() => "problem",
        Way::More(..) => "unknown",
    })
}

/// The same for a person.
pub(super) fn how(answered: &Answered) -> Option<String> {
    let scan = answered.within.scanned.as_ref()?;
    let all = |by: &[String]| by.join(", ");
    let how = match scan.way.as_ref()? {
        Way::Kept => "only the data tells the calls apart: keep the result".to_owned(),
        Way::Table(by) => format!(
            "it only asks what is the same as {}: keep the elements in a hash table by that",
            all(by)
        ),
        Way::Sorted(by) => format!(
            "it only asks what comes before or after {}: sort the elements once and search by \
             halves, with sums kept along if it adds them up",
            all(by)
        ),
        Way::Ranges(by) => format!(
            "it only asks for the places between {}: keep prefix sums, or a sparse table or a \
             segment tree for the least or the most",
            all(by)
        ),
        Way::More(by, _) => match &answered.answer {
            Some(answer) => answer::how(answer, &all(by)),
            None => format!(
                "what it does with {} is more than to compare, so each call may need all of them: no \
                 better way is known here",
                all(by)
            ),
        },
    };
    let is_known = answered
        .answer
        .as_ref()
        .is_some_and(|it| !it.better.is_empty());
    let follows = match (scan.data, scan.way.as_ref()?) {
        (Data::Changing, Way::Kept) => {
            ", brought up to date with what changes; a heap, if it wants the least or the most"
        }
        (Data::Changing, Way::More(..)) if is_known => {
            ", if what is kept can be brought up to date with what changes"
        }
        (Data::Changing, Way::Table(_) | Way::Sorted(_) | Way::Ranges(_)) => {
            ", brought up to date with what changes"
        }
        (Data::Same, _) | (Data::Changing, Way::More(..)) => "",
    };
    Some(how + follows)
}
