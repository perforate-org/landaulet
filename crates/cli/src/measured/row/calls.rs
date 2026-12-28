//! Some calls in a row, told only by what they cost together.

/// A call that costs far more than the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dear {
    /// Which call it is, the first of the row being 1.
    pub(crate) call: u32,
    pub(crate) cost: f64,
}

/// The calls after the `from`-th up to the `to`-th, and what they cost together.
#[derive(Clone, Copy)]
pub(super) struct Calls {
    pub(super) from: u32,
    pub(super) to: u32,
    /// What all the calls before them cost.
    pub(super) before: f64,
    pub(super) cost: f64,
}

impl Calls {
    pub(super) fn count(self) -> u32 {
        self.to.saturating_sub(self.from)
    }

    /// The call, where it is a dear one alone.
    pub(super) fn dear(self) -> Dear {
        Dear {
            call: self.to,
            cost: self.cost,
        }
    }

    /// Where to cut them in two.
    pub(super) fn middle(self) -> u32 {
        u32::midpoint(self.from, self.to)
    }

    /// What each costs on average.
    pub(super) fn each(self) -> f64 {
        self.cost / f64::from(self.count().max(1))
    }

    /// What the dearest costs if all the others cost what is usual.
    pub(super) fn without(self, usual: f64) -> f64 {
        self.cost - usual * f64::from(self.count().saturating_sub(1))
    }

    /// The two halves, where the calls up to the middle cost `middle`.
    pub(super) fn halves(self, middle: f64) -> [Self; 2] {
        let to = self.middle();
        let cost = middle - self.before;
        let first = Self { to, cost, ..self };
        let second = Self {
            from: to,
            before: middle,
            cost: self.cost - cost,
            ..self
        };
        [first, second]
    }
}

/// What a call usually costs: what those of the cheapest group do.
pub(super) fn usual(groups: &[Calls]) -> f64 {
    let each = groups.iter().map(|group| group.each());
    each.fold(f64::INFINITY, f64::min).max(0.0)
}
