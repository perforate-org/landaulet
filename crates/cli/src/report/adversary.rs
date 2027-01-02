//! How it is put what a search for dearer inputs came to.

use std::collections::BTreeMap;

use landaulet_core::{Order, Sizes, number};
use landaulet_protocol::{Given, Values};
use serde::{Deserialize, Serialize};

use crate::finding::adversary::{Adversary, Found, Stands};
use crate::measured::tried::adversary::recipe::{Fill, Move, Recipe, Scope, Start, Step};
use crate::measured::tried::adversary::{Plan, Unlike};

/// The most values of a sequence to show.
const SHOWN: usize = 16;

/// The result as other programs, and the report made of what they are given, read it.
#[derive(Serialize, Deserialize)]
pub(super) struct Told {
    verdict: Verdict,
    /// How many inputs were tried.
    tried: usize,
    /// How each sequence of the dearest is made that is not as the driver makes it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    inputs: BTreeMap<String, String>,
    /// How the cost grows on them, one of these. None where several sizes grew side by side.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    orders: Vec<String>,
    /// How many times as much as the usual input it costs at most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    times: Option<f64>,
    /// The smallest that shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    example: Option<Example>,
    /// The same in words.
    found: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    details: Vec<String>,
}

/// An input: what the driver makes of the sizes, with the sequences given in place of its own.
#[derive(Serialize, Deserialize)]
struct Example {
    sizes: BTreeMap<String, f64>,
    with: Given,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    /// An input like the driver's own shows that the declaration is wrong.
    Broken,
    /// One that is unlike them would.
    BrokenIfAllowed,
    Unclear,
    Holds,
    /// Nothing is declared for the worst.
    Undeclared,
}

impl Told {
    pub(super) fn of(adversary: &Adversary, cost: &str) -> Self {
        let tried = adversary.tried;
        let Some(found) = &adversary.found else {
            return Self {
                verdict: if tried == 0 {
                    Verdict::Unclear
                } else {
                    Verdict::Holds
                },
                tried,
                inputs: BTreeMap::new(),
                orders: Vec::new(),
                times: None,
                example: None,
                found: if tried == 0 {
                    "nothing was seen in the driver's inputs that could be put in another order"
                        .to_owned()
                } else {
                    format!("none of {tried} other inputs costs more than the driver's own")
                },
                details: Vec::new(),
            };
        };
        let hard = &found.hard;
        let example = hard.example.as_ref();
        let recipes = hard.plan.recipes();
        Self {
            verdict: verdict(found),
            tried,
            inputs: recipes
                .map(|(name, it)| (name.to_owned(), made(it)))
                .collect(),
            orders: match &found.stands {
                Stands::Faster(_, orders) | Stands::Undeclared(orders) => {
                    orders.iter().map(ToString::to_string).collect()
                }
                Stands::Within(_) | Stands::Unclear(_) => Vec::new(),
            },
            times: Some(hard.most.times),
            example: example.map(|it| Example {
                sizes: sizes(&it.times.at),
                with: it.given.clone(),
            }),
            found: said(found, tried, cost),
            details: details(found),
        }
    }

    /// What was found, and on what input.
    pub(super) fn lines(&self) -> Vec<String> {
        [&self.found]
            .into_iter()
            .chain(&self.details)
            .cloned()
            .collect()
    }

    /// How much it matters in SARIF. None if nothing was found.
    pub(super) const fn level(&self) -> Option<&'static str> {
        match self.verdict {
            Verdict::Broken => Some("error"),
            Verdict::BrokenIfAllowed => Some("warning"),
            Verdict::Unclear | Verdict::Holds | Verdict::Undeclared => None,
        }
    }
}

fn verdict(found: &Found) -> Verdict {
    match found.stands {
        Stands::Faster(..) if found.hard.unlike.is_empty() => Verdict::Broken,
        Stands::Faster(..) => Verdict::BrokenIfAllowed,
        Stands::Unclear(_) => Verdict::Unclear,
        Stands::Within(_) => Verdict::Holds,
        Stands::Undeclared(_) => Verdict::Undeclared,
    }
}

fn sizes(sizes: &Sizes) -> BTreeMap<String, f64> {
    let sizes = sizes.iter();
    sizes.map(|(name, size)| (name.to_owned(), size)).collect()
}

fn said(found: &Found, tried: usize, cost: &str) -> String {
    let inputs = where_(&found.hard.plan);
    match &found.stands {
        Stands::Faster(declared, orders) => {
            let grows = grows(cost, orders);
            format!("GROWS FASTER than {cost} ∈ {declared}, as declared, where {inputs}{grows}")
        }
        Stands::Unclear(declared) => format!(
            "the measurements do not tell whether {cost} ∈ {declared}, as declared, where {inputs}"
        ),
        Stands::Within(declared) => {
            format!("{cost} ∈ {declared}, as declared, on the dearest of {tried} other inputs too")
        }
        Stands::Undeclared(orders) => {
            let grows = grows(cost, orders);
            format!("nothing is declared of the worst: {inputs}, for one{grows}")
        }
    }
}

fn grows(cost: &str, orders: &[Order]) -> String {
    match orders {
        [] => String::new(),
        [order] => format!(": {cost} ∈ {order}"),
        several => {
            let several: Vec<_> = several.iter().map(ToString::to_string).collect();
            format!(": {cost} in one of {}", several.join(", "))
        }
    }
}

fn details(found: &Found) -> Vec<String> {
    let hard = &found.hard;
    let tenth = |times: f64| number((times * 10.0).round() / 10.0);
    let most = tenth(hard.most.times);
    let mut lines = vec![match found.stands {
        Stands::Within(_) => format!(
            "at most {most} times the usual, at {}, where {}",
            hard.most.at,
            where_(&hard.plan)
        ),
        Stands::Faster(..) | Stands::Unclear(_) | Stands::Undeclared(_) => {
            format!("{most} times the usual at {}", hard.most.at)
        }
    }];
    if matches!(found.stands, Stands::Within(_)) {
        return lines;
    }
    lines.extend(hard.example.as_ref().map(|example| {
        let given = example.given.iter();
        let given = given.map(|(name, values)| format!("{name} = {}", shown(values)));
        format!(
            "{} times the usual already at {}: {}",
            tenth(example.times.times),
            example.times.at,
            given.collect::<Vec<_>>().join(", ")
        )
    }));
    lines.extend(hard.unlike.iter().map(|(name, unlike)| match unlike {
        Unlike::Repeats => {
            format!("unlike the driver's own inputs, where {name} never holds the same twice")
        }
        Unlike::OutOfRange => {
            format!(
                "unlike the driver's own inputs, where {name} holds no numbers as large or small"
            )
        }
    }));
    lines
}

fn shown(values: &Values) -> String {
    fn list<T: ToString>(values: &[T]) -> String {
        let mut words: Vec<_> = values.iter().take(SHOWN).map(T::to_string).collect();
        if values.len() > SHOWN {
            words.push("…".to_owned());
        }
        format!("[{}]", words.join(", "))
    }
    match values {
        Values::Integers(values) => list(values),
        Values::Numbers(values) => list(values),
        Values::Text(text) => {
            let more = if text.chars().count() > SHOWN {
                "…"
            } else {
                ""
            };
            format!("{:?}{more}", text.chars().take(SHOWN).collect::<String>())
        }
        Values::Ranks(ranks) => format!("the elements in the order {}", list(ranks)),
    }
}

/// `xs is in ascending order and key is all the same`.
fn where_(plan: &Plan) -> String {
    let recipes = plan.recipes();
    let each = recipes.map(|(name, recipe)| format!("{name} is {}", made(recipe)));
    each.collect::<Vec<_>>().join(" and ")
}

/// `"<?" again and again`.
fn again(start: &Start, piece: &str) -> String {
    match start {
        Start::Same => format!("{piece:?} again and again"),
        Start::Own => {
            format!("as it was for the first half, and then {piece:?} again and again")
        }
        Start::Other(first) => {
            format!("{first:?} again and again, and from the middle on {piece:?}")
        }
    }
}

fn made(recipe: &Recipe) -> String {
    const LAST_FIRST: Step = Step {
        scope: Scope::All,
        how: Move::Reverse,
    };
    let (fill, steps) = match (&recipe.fill, recipe.steps.as_slice()) {
        (Fill::Again(start, piece), _) => return again(start, piece),
        (Fill::Own, [LAST_FIRST, steps @ ..]) => ("in descending order", steps),
        (Fill::Own, steps) => ("in ascending order", steps),
        (Fill::Same, steps) => ("all the same", steps),
        (Fill::OneOther, [LAST_FIRST, steps @ ..]) => {
            ("all the same but for a greater one at the start", steps)
        }
        (Fill::OneOther, steps) => ("all the same but for a greater one at the end", steps),
        (Fill::Two, steps) => ("one value and from the middle on a greater one", steps),
        (Fill::Close, [LAST_FIRST, steps @ ..]) => {
            ("values close to each other in descending order", steps)
        }
        (Fill::Close, steps) => ("values close to each other in ascending order", steps),
        (Fill::Multiples, steps) => ("multiples of 65536 in ascending order", steps),
    };
    let steps = steps.iter().map(|step| {
        let how = match step.how {
            Move::Reverse => "reversed",
            Move::Riffle => "with its halves interleaved",
            Move::Unriffle => "with every other one moved to the front",
            Move::SwapHalves => "with its halves swapped",
            Move::FirstLast => "with the first one moved to the end",
            Move::LastFirst => "with the last one moved to the front",
        };
        match step.scope {
            Scope::All => format!(", then {how}"),
            Scope::FirstHalf => format!(", then the first half {how}"),
            Scope::SecondHalf => format!(", then the second half {how}"),
        }
    });
    [fill.to_owned()].into_iter().chain(steps).collect()
}
