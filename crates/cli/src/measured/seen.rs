//! The calls within a measured function, as seen from outside.

use std::collections::BTreeMap;

use serde::Deserialize;

/// What `driver observe` prints: the calls within one call of a function, itself among them.
///
/// Values are told by numbers, the same for those that hold the same.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Observed {
    functions: Vec<ObservedFunction>,
    /// None if there were too many to look at.
    calls: Option<Vec<ObservedCall>>,
    /// How many elements each value holds, by its number, if not one. None where that cannot be told.
    #[serde(default)]
    held: BTreeMap<u32, Option<u32>>,
    /// How many of them were not in what the same input held in the call before, by the number of
    /// the value, if that is known.
    #[serde(default)]
    fresh: BTreeMap<u32, u32>,
    /// The symbols of those that were called too often to look at each call.
    #[serde(skip)]
    crowded: Vec<String>,
    /// The numbers that single values are.
    #[serde(skip)]
    single: BTreeMap<u32, f64>,
    /// How many parts the others have.
    #[serde(skip)]
    long: BTreeMap<u32, f64>,
    /// What the function called costs, if not all that it runs is that of the calls.
    #[serde(skip)]
    cost: Option<f64>,
}

/// A function that was called.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ObservedFunction {
    name: String,
    /// What its result may depend on: the names of its parameters, and of the variables outside
    /// it that it uses.
    inputs: Vec<String>,
    /// How many elements each input holds whatever the call, where its type says so.
    #[serde(default)]
    fixed: Vec<Option<u32>>,
    #[serde(skip)]
    symbol: String,
    /// What a loop, or what the language itself goes through data with, does with each input, if
    /// that is told.
    #[serde(default)]
    uses: Option<Vec<Use>>,
    /// What that comes to, if it is something known.
    #[serde(default)]
    asks: Option<Ask>,
}

/// What a loop asks of its data that is more than to compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Ask {
    gathers: Gathers,
    each: Each,
}

/// How what is told of each element is put together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Gathers {
    Least,
    Most,
    Sum,
    /// Those elements of which it is so.
    Any,
}

/// What is told of an element, given what is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Each {
    /// How far two numbers are from each other.
    Distance,
    /// The same of two points in the plane.
    Plane,
    /// The same of two points of any dimension.
    Points,
    /// The value of a line at a place.
    Line,
    /// The inner product with a vector of two numbers.
    Direction,
    /// The same with any vector.
    Product,
    /// The value of a polynomial of a fixed degree.
    Polynomial,
    /// The element times a power as high as its place.
    Power,
    /// The sine or cosine of a product.
    Wave,
    /// The exponential of a square less than zero.
    Gaussian,
    /// How many bits differ.
    Bits,
    /// The exclusive or.
    Xor,
    /// The greatest common divisor.
    Divisor,
    /// Whether the element holds it.
    Member,
}

/// What each element of some data is given an input for. The later, the more it takes to answer
/// without going through all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Use {
    /// The same is done with it, whatever the element holds.
    Free,
    /// To tell whether what it holds is the same.
    Equal,
    /// To tell whether what it holds comes before or after.
    Order,
    /// To tell whether its place comes before or after.
    Place,
    /// Anything else.
    Mixed,
}

/// One call: `[function, within, inputs, result, changed, instructions]`, in the order in which
/// they started.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ObservedCall(
    usize,
    Option<usize>,
    Vec<Option<u32>>,
    Option<u32>,
    Option<bool>,
    f64,
);

impl Observed {
    pub(crate) fn new(functions: Vec<ObservedFunction>, calls: Vec<ObservedCall>) -> Self {
        Self {
            functions,
            calls: Some(calls),
            held: BTreeMap::new(),
            fresh: BTreeMap::new(),
            crowded: Vec::new(),
            single: BTreeMap::new(),
            long: BTreeMap::new(),
            cost: None,
        }
    }

    pub(crate) fn holding(
        self,
        held: BTreeMap<u32, Option<u32>>,
        fresh: BTreeMap<u32, u32>,
    ) -> Self {
        Self {
            held,
            fresh,
            ..self
        }
    }

    pub(crate) fn with_crowded(self, crowded: Vec<String>) -> Self {
        Self { crowded, ..self }
    }

    pub(crate) fn crowded(&self) -> &[String] {
        &self.crowded
    }

    /// With what tells how large the values are: the numbers that single ones are, and the lengths
    /// of the others.
    pub(crate) fn sized(self, single: BTreeMap<u32, f64>, long: BTreeMap<u32, f64>) -> Self {
        Self {
            single,
            long,
            ..self
        }
    }

    /// How many parts a value has, whatever each of them holds.
    pub(crate) fn long(&self, value: u32) -> Option<f64> {
        self.long.get(&value).copied()
    }

    /// The number that a value is, if it is a single one.
    pub(crate) fn single(&self, value: u32) -> Option<f64> {
        self.single.get(&value).copied()
    }

    pub(crate) fn with_cost(self, cost: Option<f64>) -> Self {
        Self { cost, ..self }
    }

    /// The instructions of the whole.
    pub(crate) fn cost(&self) -> f64 {
        let calls = self.calls.iter().flatten();
        let outermost = calls.filter(|call| call.within().is_none());
        let of_calls = || outermost.map(ObservedCall::instructions).sum();
        self.cost
            .filter(|cost| *cost > 0.0)
            .unwrap_or_else(of_calls)
    }

    /// The functions called.
    pub(crate) fn functions(&self) -> &[ObservedFunction] {
        &self.functions
    }

    /// How many elements the value with the number holds. None if that cannot be told.
    pub(crate) fn held(&self, value: u32) -> Option<f64> {
        self.held
            .get(&value)
            .copied()
            .unwrap_or(Some(1))
            .map(f64::from)
    }

    /// How many of the elements of the value with the number were new when it was first given. All
    /// if no more is known, and None if that cannot be told either.
    pub(crate) fn fresh(&self, value: u32) -> Option<f64> {
        let fresh = self.fresh.get(&value).copied().map(f64::from);
        let held = self.held(value);
        held.map(|held| fresh.map_or(held, |fresh| fresh.min(held)))
    }

    /// The calls, in the order in which they started. None if there were too many to see all.
    pub(crate) fn calls(&self) -> Option<&[ObservedCall]> {
        self.calls.as_deref()
    }
}

impl ObservedFunction {
    pub(crate) fn new(name: &str, inputs: Vec<String>) -> Self {
        Self {
            name: name.to_owned(),
            inputs,
            fixed: Vec::new(),
            symbol: String::new(),
            uses: None,
            asks: None,
        }
    }

    pub(crate) fn holding(self, fixed: Vec<Option<u32>>) -> Self {
        Self { fixed, ..self }
    }

    pub(crate) fn with_symbol(self, symbol: String) -> Self {
        Self { symbol, ..self }
    }

    pub(crate) fn symbol(&self) -> &str {
        &self.symbol
    }

    /// How many elements an input holds in every call. None if that differs, or is not known.
    pub(crate) fn fixed(&self, input: usize) -> Option<f64> {
        self.fixed.get(input).copied().flatten().map(f64::from)
    }

    pub(crate) fn uses(&self) -> Option<&[Use]> {
        self.uses.as_deref()
    }

    pub(crate) fn asks(&self) -> Option<Ask> {
        self.asks
    }

    /// The function's name.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The names of what its result may depend on.
    pub(crate) fn inputs(&self) -> &[String] {
        &self.inputs
    }
}

impl ObservedCall {
    /// The number of a call that returns nothing.
    pub(crate) const NOTHING: u32 = 0;

    pub(crate) fn new(
        function: usize,
        within: Option<usize>,
        inputs: Vec<Option<u32>>,
        instructions: f64,
    ) -> Self {
        Self(function, within, inputs, None, None, instructions)
    }

    pub(crate) fn returning(mut self, result: Option<u32>, changed: Option<bool>) -> Self {
        (self.3, self.4) = (result, changed);
        self
    }

    pub(crate) fn add_instructions(&mut self, of_within: f64) {
        self.5 += of_within;
    }

    /// Which of the functions it calls.
    pub(crate) fn function(&self) -> usize {
        self.0
    }

    /// The call that it was made in, if that was seen.
    pub(crate) fn within(&self) -> Option<usize> {
        self.1
    }

    /// What each input held when the call started. None for one that cannot be read.
    pub(crate) fn inputs(&self) -> &[Option<u32>] {
        &self.2
    }

    /// What it returned. None if that cannot be read.
    pub(crate) fn result(&self) -> Option<u32> {
        self.3
    }

    /// Whether an input held something else when the call ended. None if that cannot be told.
    pub(crate) fn changed(&self) -> Option<bool> {
        self.4
    }

    /// The instructions of the call, with those of the calls within it.
    pub(crate) fn instructions(&self) -> f64 {
        self.5
    }
}
