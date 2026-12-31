//! What the machine code says of who may call whom. The prototype asks `nm` and `objdump`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::process::Command;

use crate::Failure;

pub(super) struct Code {
    /// The name that a person writes, by symbol.
    names: BTreeMap<String, String>,
    calls: BTreeMap<String, BTreeSet<String>>,
}

fn output(program: &str, arguments: &[&str]) -> Result<String, Failure> {
    let output = Command::new(program).args(arguments).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl Code {
    pub(super) fn read(path: &str) -> Result<Self, Failure> {
        let (raw, plain) = (output("nm", &["-p", path])?, output("nm", &["-pC", path])?);
        let mut names = BTreeMap::new();
        let mut starts = BTreeMap::new();
        for (raw, plain) in raw.lines().zip(plain.lines()) {
            let mut raw = raw.splitn(3, ' ');
            let (Some(start), Some("t" | "T" | "w" | "W"), Some(symbol)) =
                (raw.next(), raw.next(), raw.next())
            else {
                continue;
            };
            let name = plain.splitn(3, ' ').nth(2).unwrap_or_default();
            starts.insert(start.trim_start_matches('0').to_owned(), symbol.to_owned());
            names.insert(symbol.to_owned(), written(name));
        }
        // Where the address of a function is kept that is called by it.
        let mut kept = BTreeMap::new();
        for line in output("readelf", &["-rW", path])?.lines() {
            let words: Vec<_> = line.split_whitespace().collect();
            if let [at, _, "R_X86_64_RELATIVE", to] = words.as_slice()
                && let Some(symbol) = starts.get(*to)
            {
                kept.insert(at.trim_start_matches('0').to_owned(), symbol.clone());
            }
        }
        let mut calls: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut now = String::new();
        for line in output("objdump", &["-d", "--no-show-raw-insn", path])?.lines() {
            if let Some(start) = line.strip_suffix(">:") {
                start
                    .split_once('<')
                    .map_or("", |it| it.1)
                    .clone_into(&mut now);
            } else if let Some((_, at)) = line.split_once("(%rip)        # ") {
                let at = at.split(' ').next().unwrap_or_default();
                if let Some(symbol) = kept.get(at) {
                    calls.entry(now.clone()).or_default().insert(symbol.clone());
                }
            } else if let Some(target) = line.strip_suffix('>').and_then(|it| it.rsplit_once('<')) {
                // One within a function is a jump of its own.
                if target.1 != now && names.contains_key(target.1) {
                    calls
                        .entry(now.clone())
                        .or_default()
                        .insert(target.1.to_owned());
                }
            }
        }
        Ok(Self { names, calls })
    }

    /// The symbols that a declaration may name.
    pub(super) fn symbols_of(&self, name: &str) -> BTreeSet<String> {
        let ends = format!("::{name}");
        let is_it = |it: &String| it == name || it.ends_with(&ends);
        let found = self.names.iter().filter(|(_, it)| is_it(it));
        found.map(|(symbol, _)| symbol.clone()).collect()
    }

    /// The declared functions that one may call, itself or by others that declare nothing, each
    /// with a shortest way there.
    pub(super) fn reaches(
        &self,
        from: &str,
        declared: impl Fn(&str) -> Option<String>,
    ) -> Vec<(String, Vec<String>)> {
        let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut known = BTreeSet::from([from]);
        let mut next = VecDeque::from([(from, Vec::new())]);
        while let Some((symbol, way)) = next.pop_front() {
            for called in self.calls.get(symbol).into_iter().flatten() {
                let mut way = way.clone();
                way.push(self.names.get(called).cloned().unwrap_or_default());
                if let Some(name) = declared(called) {
                    found.entry(name).or_insert(way);
                } else if known.insert(called) {
                    next.push_back((called, way));
                }
            }
        }
        found.into_iter().collect()
    }
}

/// `<a::B as c::D>::e` and `<a::B>::e` as `a::B::e`, without what is generic.
fn written(name: &str) -> String {
    let mut plain = String::new();
    let mut rest = name;
    if let Some(inner) = name.strip_prefix('<') {
        let mut depth = 1_usize;
        let end = inner.char_indices().find(|(_, it)| {
            match it {
                '<' => depth = depth.saturating_add(1),
                '>' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0
        });
        if let Some((end, _)) = end {
            let (of, after) = inner.split_at(end);
            plain.push_str(of.split(" as ").next().unwrap_or_default());
            rest = after.get(1..).unwrap_or_default();
        }
    }
    plain.push_str(rest);
    plain.split("::<").next().unwrap_or_default().to_owned()
}
