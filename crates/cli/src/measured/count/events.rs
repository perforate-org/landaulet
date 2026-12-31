//! Callgrind event sets (`--cache-sim=yes`, `--branch-sim=yes`) and parsed counts.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::Metric;

/// Extra deterministic metrics requested alongside instruction counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Metrics(BTreeSet<Metric>);

impl Metrics {
    /// Whether Callgrind can measure `metric` directly.
    pub(crate) fn is_callgrind(metric: &Metric) -> bool {
        matches!(
            metric,
            Metric::L1Misses | Metric::LlMisses | Metric::Branches | Metric::Mispredicts
        )
    }

    /// Whether Valgrind DHAT measures `metric`.
    pub(crate) fn is_dhat(metric: &Metric) -> bool {
        matches!(metric, Metric::Space | Metric::Allocs)
    }

    /// Adds any built-in or custom metric.
    pub(crate) fn insert(&mut self, metric: Metric) {
        self.0.insert(metric);
    }

    /// The first enabled metric that only the driver itself can count.
    pub(crate) fn driver_only(&self) -> Option<&Metric> {
        self.0.iter().find(|metric| {
            matches!(
                metric,
                Metric::Calls
                    | Metric::States
                    | Metric::Solved
                    | Metric::Nodes
                    | Metric::Live
                    | Metric::Scanned
                    | Metric::Elements
                    | Metric::Custom(_)
            )
        })
    }

    /// Whether any extra Callgrind simulation metric is enabled.
    pub(crate) fn has_callgrind(&self) -> bool {
        self.0.iter().any(Self::is_callgrind)
    }

    /// Whether any DHAT heap metric (`space` or `allocs`) is enabled.
    pub(crate) fn has_dhat(&self) -> bool {
        self.0.iter().any(Self::is_dhat)
    }

    /// Whether `metric` is enabled.
    pub(crate) fn contains(&self, metric: &Metric) -> bool {
        self.0.contains(metric)
    }

    /// All enabled metrics in canonical order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Metric> {
        self.0.iter()
    }

    /// The enabled Callgrind metrics in canonical order.
    pub(crate) fn callgrind_iter(&self) -> impl Iterator<Item = &Metric> {
        self.0.iter().filter(|m| Self::is_callgrind(m))
    }

    /// Extra Valgrind Callgrind flags needed to collect the Callgrind metrics.
    pub(super) fn callgrind_args(&self) -> Vec<&'static str> {
        let mut args = Vec::new();
        if self.0.contains(&Metric::L1Misses) || self.0.contains(&Metric::LlMisses) {
            args.push("--cache-sim=yes");
        }
        if self.0.contains(&Metric::Branches) || self.0.contains(&Metric::Mispredicts) {
            args.push("--branch-sim=yes");
        }
        args
    }
}

/// All deterministic event counts collected for one driver run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    instructions: u64,
    metrics: BTreeMap<Metric, u64>,
}

impl Counts {
    pub(super) fn from_counted(counted: &landaulet_protocol::Counted) -> Self {
        let mut metrics = BTreeMap::new();
        for (name, value) in counted.metrics() {
            if let Some(metric) = Metric::parse_custom(name) {
                metrics.insert(metric, value);
            }
        }
        Self {
            instructions: counted.instructions(),
            metrics,
        }
    }

    pub(super) fn instructions(&self) -> u64 {
        self.instructions
    }

    pub(super) fn metric(&self, metric: &Metric) -> Option<u64> {
        self.metrics.get(metric).copied()
    }

    /// Parses Callgrind's `Events : ...` and `Collected : ...` lines from stderr.
    pub(super) fn from_stderr(stderr: &str) -> Option<Self> {
        let names = stderr
            .lines()
            .find_map(|line| line.split_once("Events    : ").map(|(_, rest)| rest))?;
        let values = stderr
            .lines()
            .find_map(|line| line.split_once("Collected : ").map(|(_, rest)| rest))?;
        Self::from_pairs(names, values)
    }

    /// Parses `events: ...` and `summary: ...` from one Callgrind dump section.
    pub(super) fn from_dump(section: &str) -> Option<Self> {
        let names = section
            .lines()
            .find_map(|line| line.strip_prefix("events: "))?;
        let values = section
            .lines()
            .find_map(|line| line.strip_prefix("summary: "))?;
        Self::from_pairs(names, values)
    }

    fn from_pairs(names: &str, values: &str) -> Option<Self> {
        let mut events = BTreeMap::new();
        for (name, raw) in names.split_whitespace().zip(values.split_whitespace()) {
            events.insert(name, raw.parse::<u64>().ok()?);
        }
        let instructions = *events.get("Ir")?;
        let mut metrics = BTreeMap::new();
        if let Some(l1) = sum_all(&events, &["I1mr", "D1mr", "D1mw"]) {
            metrics.insert(Metric::L1Misses, l1);
        }
        if let Some(ll) = sum_all(&events, &["ILmr", "DLmr", "DLmw"]) {
            metrics.insert(Metric::LlMisses, ll);
        }
        if let Some(branches) = sum_all(&events, &["Bc", "Bi"]) {
            metrics.insert(Metric::Branches, branches);
        }
        if let Some(mispredicts) = sum_all(&events, &["Bcm", "Bim"]) {
            metrics.insert(Metric::Mispredicts, mispredicts);
        }
        Some(Self {
            instructions,
            metrics,
        })
    }
}

fn sum_all(events: &BTreeMap<&str, u64>, keys: &[&str]) -> Option<u64> {
    let mut total = 0_u64;
    for key in keys {
        total = total.saturating_add(*events.get(key)?);
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use landaulet_core::Metric;

    use super::{Counts, Metrics};

    #[test]
    fn parses_ir_only_and_full_cache_branch_events() {
        let ir_only = "==1== Events    : Ir\n==1== Collected : 12345\n";
        let counts = Counts::from_stderr(ir_only);
        assert_eq!(counts.as_ref().map(Counts::instructions), Some(12345));
        assert_eq!(
            counts.as_ref().and_then(|c| c.metric(&Metric::L1Misses)),
            None
        );

        let full = "events: Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw Bc Bcm Bi Bim\n\
            summary: 922392 215138 131103 2467 3196 2677 2383 1644 2600 134340 8538 6978 685\n";
        let counts = Counts::from_dump(full);
        assert_eq!(counts.as_ref().map(Counts::instructions), Some(922_392));
        assert_eq!(
            counts.as_ref().and_then(|c| c.metric(&Metric::L1Misses)),
            Some(2467 + 3196 + 2677)
        );
        assert_eq!(
            counts.as_ref().and_then(|c| c.metric(&Metric::LlMisses)),
            Some(2383 + 1644 + 2600)
        );
        assert_eq!(
            counts.as_ref().and_then(|c| c.metric(&Metric::Branches)),
            Some(134_340 + 6978)
        );
        assert_eq!(
            counts.as_ref().and_then(|c| c.metric(&Metric::Mispredicts)),
            Some(8538 + 685)
        );
    }

    #[test]
    fn converts_driver_counted_builtin_and_custom_metrics() {
        let counted = landaulet_protocol::Counted::new(42)
            .with_metric("space", 1024)
            .with_metric("message_bytes", 256)
            .with_metric("queries", 3);
        let counts = Counts::from_counted(&counted);
        assert_eq!(counts.instructions(), 42);
        assert_eq!(counts.metric(&Metric::Space), Some(1024));
        assert_eq!(
            counts.metric(&Metric::Custom("message_bytes".to_owned())),
            Some(256)
        );
        assert_eq!(
            counts.metric(&Metric::Custom("queries".to_owned())),
            Some(3)
        );
    }

    #[test]
    fn maps_metrics_to_callgrind_simulation_flags() {
        let mut metrics = Metrics::default();
        assert!(metrics.callgrind_args().is_empty());
        metrics.insert(Metric::Space);
        assert!(metrics.callgrind_args().is_empty());
        metrics.insert(Metric::L1Misses);
        assert_eq!(metrics.callgrind_args(), vec!["--cache-sim=yes"]);
        metrics.insert(Metric::Mispredicts);
        assert_eq!(
            metrics.callgrind_args(),
            vec!["--cache-sim=yes", "--branch-sim=yes"]
        );
    }
}
