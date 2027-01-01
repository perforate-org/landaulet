//! What the prover has to understand besides numbers and slices: structs, methods, closures, iterators,
//! texts and maps.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub struct Matrix {
    pub rows: Vec<Vec<u32>>,
    pub name: String,
}

impl Matrix {
    pub fn total(&self) -> u32 {
        let mut sum = 0;
        for row in &self.rows {
            for x in row {
                sum += x;
            }
        }
        sum
    }

    pub fn traces(&self) -> Vec<u32> {
        self.rows.iter().map(|row| row.iter().sum()).collect()
    }

    pub fn copies(&self, count: usize) -> Vec<Matrix> {
        (0..count)
            .map(|_| Matrix { rows: self.rows.clone(), name: self.name.clone() })
            .collect()
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for row in &self.rows {
            write!(out, "{}: {}", self.name, row.len())?;
        }
        Ok(())
    }
}

pub fn matrix_total(rows: Vec<Vec<u32>>, name: String) -> u32 {
    let matrix = Matrix { rows, name };
    matrix.total() + matrix.traces().len() as u32
}

pub fn matrix_shown(rows: Vec<Vec<u32>>, name: String) -> String {
    Matrix { rows, name }.to_string()
}

/// Never ends if there is anything in it: it goes over what it makes longer.
pub fn grows(xs: &mut Vec<u32>) {
    let mut i = 0;
    while i < xs.len() {
        let x = xs[i];
        xs.push(x);
        i += 1;
    }
}

/// Writes through a reference that it takes anew each turn.
pub fn adds(xs: &[u32], sums: &mut Vec<Vec<u32>>) {
    for &x in xs {
        if let Some(last) = sums.last_mut() {
            last.push(x);
        }
    }
}

pub fn count_all(sums: &[Vec<u32>]) -> usize {
    let mut count = 0;
    for each in sums {
        let mut i = 0;
        while i < each.len() {
            i += 1;
            count += 1;
        }
    }
    count
}

/// Each may be longer than any was after what was added.
pub fn added_then_counted(xs: &[u32], sums: &mut Vec<Vec<u32>>) -> usize {
    adds(xs, sums);
    count_all(sums)
}

/// What it goes over last is as long as the turns before made it.
pub fn doubled(xs: &[u32]) -> usize {
    let mut all = Vec::new();
    for &x in xs {
        for &y in xs {
            all.push(x + y);
        }
    }
    let mut count = 0;
    for _ in &all {
        count += 1;
    }
    count
}

pub struct Stack {
    items: Vec<u32>,
}

impl Stack {
    pub fn take(&mut self) -> Option<u32> {
        self.items.pop()
    }

    pub fn drain(&mut self) -> u32 {
        let mut last = 0;
        while let Some(x) = self.take() {
            last = x;
        }
        last
    }

    /// Never ends if there is anything in it.
    pub fn refill(&mut self) {
        while let Some(x) = self.take() {
            self.items.push(x);
        }
    }
}

pub fn drained(items: Vec<u32>) -> u32 {
    Stack { items }.drain()
}

pub fn evens(xs: &[u32]) -> u32 {
    let mut count = 0;
    for _ in xs.iter().filter(|x| **x % 2 == 0) {
        count += 1;
    }
    count
}

pub fn joined(words: &[String]) -> String {
    let mut all = String::new();
    for word in words {
        all.push_str(word);
    }
    all
}

pub fn all_pairs(xs: &[u32]) -> Vec<(u32, u32)> {
    xs.iter().flat_map(|a| xs.iter().map(move |b| (*a, *b))).collect()
}

/// How often each is there. Searches a map that is no longer than what was gone over.
pub fn counts(xs: &[u32]) -> usize {
    let mut found = BTreeMap::new();
    for &x in xs {
        *found.entry(x).or_insert(0) += 1;
    }
    found.len()
}

pub fn distinct(words: &[String]) -> usize {
    words.iter().collect::<BTreeSet<_>>().len()
}

fn apply(xs: &[u32], by: impl Fn(u32) -> usize) -> usize {
    let mut sum = 0;
    for &x in xs {
        sum += by(x);
    }
    sum
}

/// What it gives to `apply` goes over `ys` each time.
pub fn common(xs: &[u32], ys: &[u32]) -> usize {
    apply(xs, |x| ys.iter().filter(|y| **y == x).count())
}

fn slow(x: u32) -> u32 {
    let mut sum = 0;
    for i in 0..x {
        sum ^= i;
    }
    sum
}

fn either(first: fn(u32) -> u32, second: fn(u32) -> u32, x: u32) -> u32 {
    first(x) + second(x)
}

/// Two functions behind pointers of one type, of which only one is quick.
pub fn quick_and_slow(x: u32) -> u32 {
    either(|x| x, slow, x)
}

fn same<T>(x: T) -> T {
    x
}

/// Writes through what a function with a parameter hands back.
pub fn hands_back(xs: &mut Vec<u32>) -> usize {
    let mut i = 0;
    while i < xs.len() && i < 50 {
        same(&mut *xs).push(1);
        i += 1;
    }
    i
}

pub fn spelled(x: u32, name: &str) -> String {
    format!("{x} {name} {x:>5} {name}")
}

/// What it has so far is longer than each word.
pub fn reduced(words: &[String]) -> usize {
    words.iter().cloned().reduce(|all, word| format!("{all}{word}")).map_or(0, |it| it.len())
}

pub struct Bag(Vec<u32>);

impl PartialEq for Bag {
    /// Goes over the other one alone.
    fn eq(&self, other: &Self) -> bool {
        let mut sum = 0;
        for x in &other.0 {
            sum += x;
        }
        sum == 0
    }
}

pub fn same_bags(a: &[Bag], b: &[Bag]) -> bool {
    a == b
}

pub fn bags(a: Vec<Vec<u32>>, b: Vec<Vec<u32>>) -> bool {
    let (a, b): (Vec<Bag>, Vec<Bag>) =
        (a.into_iter().map(Bag).collect(), b.into_iter().map(Bag).collect());
    same_bags(&a, &b)
}

/// Ends only because the largest comes first.
pub fn falling(xs: &mut Vec<u32>) -> usize {
    xs.sort_by(|a, b| b.cmp(a));
    let mut count = 0;
    while let Some(x) = xs.pop() {
        count += 1;
        if x > 1000 {
            return count;
        }
    }
    count
}
