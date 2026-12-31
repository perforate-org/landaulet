//! Which of a program's functions stands for one that a driver declares, and what it calls.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Function, Part, Run};

use super::shares::Shares;
use crate::measured::count::trace::Trace;
use crate::measured::count::{Counting, Wanted, at_once};
use crate::measured::seen::Observed;

/// A function of the program that runs when a declared one is called.
pub(crate) struct Ran {
    pub(crate) symbol: String,
    /// The instructions that ran in the declared one but not in this.
    pub(crate) beside: u64,
}

/// The way from a function to another, by the symbols of those in between and of the last.
pub(crate) type Way = Vec<String>;

impl Counting<'_> {
    /// The one of the symbols in which most runs when the function is called, and then those that it leads to: each called once in each call of the
    /// one before, with all but one in a hundred of its instructions. Nothing if the program does
    /// not tell, or the compiler put the function into others.
    pub(crate) fn stands_for(
        &self,
        function: &Function,
        sizes: &Sizes,
        symbols: &BTreeSet<String>,
    ) -> Result<Vec<Ran>, String> {
        let run = Run::new(function.name(), Case::Average, Part::Work, 1, sizes.clone());
        let (_, trace) = self.run_valgrind(&run.to_args(), Wanted::Trace)?;
        let shares = Shares::new(trace.unwrap_or_default(), Trace::default());
        let Some(own) = shares.dearest(symbols) else {
            return Ok(Vec::new());
        };
        let all = own.1;
        let mut found = vec![own];
        while let Some((last, _)) = found.last()
            && let Some(next) = shares.only_call(last)
            && !found.contains(&next)
        {
            found.push(next);
        }
        let ran = |(symbol, count): (String, u64)| Ran {
            symbol,
            beside: all.saturating_sub(count),
        };
        Ok(found.into_iter().map(ran).collect())
    }

    /// The symbols that each of the functions may have in the program, by its name. None for one whose
    /// name nothing has that is the program's own.
    pub(crate) fn symbols_of<'a>(
        &self,
        declared: &[&'a Function],
    ) -> BTreeMap<&'a str, BTreeSet<String>> {
        let words: BTreeSet<_> = declared.iter().map(|it| last_word(it.name())).collect();
        let may_be = self
            .past
            .symbols(|symbol| words.iter().any(|word| symbol.contains(word)));
        let names = self.names(&may_be);
        let mut found: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for function in declared {
            let word = last_word(function.name());
            let own = names.iter().filter(|(_, name)| last_word(name) == word);
            let own: BTreeSet<_> = own.map(|(symbol, _)| symbol.clone()).collect();
            if !own.is_empty() {
                found.insert(function.name(), own);
            }
        }
        found
    }

    /// The names on a way to a function, but for those that are not the program's own.
    pub(crate) fn written(&self, way: &Way) -> Vec<String> {
        let names = self.names(&way.iter().cloned().collect());
        way.iter().filter_map(|it| names.get(it).cloned()).collect()
    }

    /// What the program's text calls those of the functions that are its own, by symbol.
    fn names(&self, symbols: &BTreeSet<String>) -> BTreeMap<String, String> {
        let watched = self.program.as_ref().and_then(|it| it.watch(symbols));
        watched.map(|it| it.names()).unwrap_or_default()
    }

    /// The declared functions that the code of one leads to, itself or by others that declare
    /// nothing, each with a shortest way there. `declared` tells the name of one by its symbol, and `leads`
    /// keeps what the code of each leads to.
    pub(crate) fn reached<'a>(
        &self,
        from: &str,
        declared: &impl Fn(&str) -> Option<&'a str>,
        leads: &mut BTreeMap<String, Way>,
    ) -> BTreeMap<&'a str, Way> {
        let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut known = BTreeSet::from([from.to_owned()]);
        let mut next = VecDeque::from([(from.to_owned(), Vec::new())]);
        while let Some((symbol, way)) = next.pop_front() {
            let called = leads.entry(symbol);
            let called = called.or_insert_with_key(|symbol| self.past.leads_to(symbol));
            for called in called {
                let way = [way.as_slice(), std::slice::from_ref(called)].concat();
                if let Some(name) = declared(called) {
                    found.entry(name).or_insert(way);
                } else if known.insert(called.clone()) {
                    next.push_back((called.clone(), way));
                }
            }
        }
        found
    }

    /// What the functions with the symbols do on each of the inputs. None where that is not seen.
    pub(crate) fn see(
        &self,
        function: &Function,
        case: Case,
        inputs: &[Sizes],
        symbols: &BTreeSet<String>,
    ) -> Result<Vec<Option<Observed>>, String> {
        let watched = self.program.as_ref().and_then(|it| it.watch(symbols));
        let each = BTreeMap::new();
        at_once(inputs, |sizes| {
            let run = Run::new(function.name(), case, Part::Work, 1, sizes.clone());
            let watched = watched.as_ref();
            Ok(watched.and_then(|it| it.observe(&run.to_args(), &each)))
        })
    }
}

/// `find` of `core::Bound::find`, `main.find` or `ns::find<int>`.
fn last_word(name: &str) -> &str {
    let plain = name.split('<').next().unwrap_or_default();
    plain.rsplit(['.', ':']).next().unwrap_or_default()
}
