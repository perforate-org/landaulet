//! What the tests ask the prover about. Nothing here says anything about cost.

pub fn sum(xs: &[u64]) -> u64 {
    let mut total = 0u64;
    for x in xs {
        total = total.wrapping_add(*x);
    }
    total
}

pub fn pairs(xs: &[u64]) -> usize {
    let mut found = 0;
    for i in 0..xs.len() {
        for j in i + 1..xs.len() {
            if xs[i] == xs[j] {
                found += 1;
            }
        }
    }
    found
}

pub fn binary_search(xs: &[u64], key: u64) -> usize {
    let mut lo = 0;
    let mut hi = xs.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] < key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

pub fn search_halves(xs: &[u64], key: u64) -> bool {
    if xs.is_empty() {
        return false;
    }
    let mid = xs.len() / 2;
    if xs[mid] == key {
        true
    } else if xs[mid] < key {
        search_halves(&xs[mid + 1..], key)
    } else {
        search_halves(&xs[..mid], key)
    }
}

pub fn gcd(a: u64, b: u64) -> u64 {
    let mut x = a;
    let mut y = b;
    while y != 0 {
        let rest = x % y;
        x = y;
        y = rest;
    }
    x
}

/// Two nested loops, but linear: the inner one never goes back.
pub fn window(xs: &[u64], limit: u64) -> usize {
    let mut best = 0;
    let mut start = 0;
    let mut total = 0u64;
    for end in 0..xs.len() {
        total = total.wrapping_add(xs[end]);
        while total > limit && start < end {
            total = total.wrapping_sub(xs[start]);
            start += 1;
        }
        if end - start + 1 > best {
            best = end - start + 1;
        }
    }
    best
}

/// Linear for a deeper reason: each element is pushed once, and so popped at most once.
pub fn next_greater(xs: &[u64]) -> usize {
    let mut waiting: Vec<u64> = Vec::new();
    let mut found = 0;
    let mut i = 0;
    while i < xs.len() {
        while !waiting.is_empty() && waiting[waiting.len() - 1] < xs[i] {
            waiting.pop();
            found += 1;
        }
        waiting.push(xs[i]);
        i += 1;
    }
    found
}

pub fn merge(xs: &[u64], ys: &[u64], out: &mut [u64]) {
    let mut i = 0;
    let mut j = 0;
    while i < xs.len() && j < ys.len() {
        if xs[i] <= ys[j] {
            out[i + j] = xs[i];
            i += 1;
        } else {
            out[i + j] = ys[j];
            j += 1;
        }
    }
    while i < xs.len() {
        out[i + j] = xs[i];
        i += 1;
    }
    while j < ys.len() {
        out[i + j] = ys[j];
        j += 1;
    }
}

pub fn partition(xs: &mut [u64]) -> usize {
    let last = xs.len() - 1;
    let mut small = 0;
    let mut i = 0;
    while i < last {
        if xs[i] < xs[last] {
            xs.swap(i, small);
            small += 1;
        }
        i += 1;
    }
    xs.swap(small, last);
    small
}

pub fn fib(n: u64) -> u64 {
    if n < 2 {
        n
    } else {
        fib(n - 1).wrapping_add(fib(n - 2))
    }
}

pub fn knapsack(weights: &[usize], best: &mut [u64]) -> u64 {
    for i in 0..weights.len() {
        for room in 0..best.len() {
            if weights[i] <= room {
                let with = best[room - weights[i]].wrapping_add(1);
                if with > best[room] {
                    best[room] = with;
                }
            }
        }
    }
    0
}

/// The table of Knuth, Morris and Pratt: linear because `fail[k - 1] < k`, which only the contents
/// of the table say.
pub fn kmp_table(pattern: &[u64], fail: &mut [usize]) {
    let mut k = 0;
    let mut i = 1;
    while i < pattern.len() {
        while k > 0 && pattern[k] != pattern[i] {
            k = fail[k - 1];
        }
        if pattern[k] == pattern[i] {
            k += 1;
        }
        fail[i] = k;
        i += 1;
    }
}

/// Looks linear, but never ends when `step` is 0.
pub fn strides(xs: &[u64], step: usize) -> u64 {
    let mut total = 0u64;
    let mut i = 0;
    while i < xs.len() {
        total = total.wrapping_add(xs[i]);
        i += step;
    }
    total
}

pub fn collatz(n: u64) -> u64 {
    let mut x = n;
    let mut steps = 0u64;
    while x > 1 {
        if x % 2 == 0 {
            x /= 2;
        } else {
            x = x.wrapping_mul(3).wrapping_add(1);
        }
        steps = steps.wrapping_add(1);
    }
    steps
}

/// Calls `odd`, which calls it.
pub fn even(n: u64) -> bool {
    n == 0 || odd(n - 1)
}

pub fn odd(n: u64) -> bool {
    n != 0 && even(n - 1)
}

pub fn joined(words: &[String]) -> usize {
    words.iter().map(String::len).sum()
}

pub struct Counter(u64);

impl Counter {
    pub fn add(&mut self, by: u64) {
        self.0 += by;
    }
}
