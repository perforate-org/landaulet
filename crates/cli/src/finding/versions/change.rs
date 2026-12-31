//! What may become of a function's promises.

use landaulet_core::Order;

use super::growth::Measured;
use super::meant::{Limited, Of};
use super::{Leaning, Standing};

/// Something that is no longer as it was.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    /// The costs that it is the same for. Empty if it is about none.
    pub(crate) of: Vec<Of>,
    pub(crate) what: What,
}

/// What became different. Of several orders, each is for other remainders or may be the one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    /// It promises less than it did.
    Weakened {
        promised: Vec<Order>,
        /// None if it can no longer be told what it promises.
        now: Vec<Order>,
        measured: Measured,
    },
    /// It was a mean over its own random choices, and now is one over the usual inputs only.
    OnlyUsual,
    /// It costs more than it declares, and did not before.
    Exceeds {
        declared: Vec<Order>,
        measured: Vec<Order>,
    },
    /// It did before, too.
    StillExceeds,
    /// It promises a greater number than it did, or none.
    LimitRaised {
        what: Limited,
        from: f64,
        to: Option<f64>,
    },
    LimitExceeded {
        what: Limited,
        most: f64,
    },
    /// It leans on something that nobody promises, and did not before.
    Leans(Leaning),
    Unsettled(Unsettled),
    /// It grows faster than it did, but no faster than it declares, if it declares anything.
    Grew {
        from: Vec<Order>,
        to: Vec<Order>,
    },
    /// It promises more than it did.
    Strengthened {
        from: Vec<Order>,
        to: Vec<Order>,
    },
}

/// Why it cannot be told whether a promise is kept.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unsettled {
    /// The measurements say neither.
    Measurements(Vec<Order>),
    /// It was measured before, and is no longer.
    Unmeasured,
    /// The two are given in other sizes, or for other remainders.
    Incomparable { from: Vec<Order>, to: Vec<Order> },
    /// It leans on this function, but nobody looked at whether it did before.
    LeantBefore(String),
}

impl Change {
    pub(super) fn new(of: Vec<Of>, what: What) -> Self {
        Self { of, what }
    }

    /// Takes in another, if it says the same of another cost. Often only one of several is measured.
    pub(super) fn takes(&mut self, other: &Self) -> bool {
        let is_new = self.what.is_less_told_than(&other.what);
        if !is_new && self.what != other.what && !other.what.is_less_told_than(&self.what) {
            return false;
        }
        if is_new {
            self.what = other.what.clone();
        }
        self.of.extend_from_slice(&other.of);
        true
    }

    pub(crate) fn standing(&self) -> Standing {
        match self.what {
            What::Weakened { .. }
            | What::OnlyUsual
            | What::Exceeds { .. }
            | What::LimitRaised { .. }
            | What::LimitExceeded { .. } => Standing::Breaks,
            What::Leans(_) => Standing::Leans,
            What::Unsettled(_) => Standing::Unsettled,
            What::StillExceeds | What::Grew { .. } | What::Strengthened { .. } => Standing::Keeps,
        }
    }
}

impl What {
    /// Whether the other says the same and also how it is measured to grow.
    fn is_less_told_than(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Weakened {
                    promised,
                    now,
                    measured: Measured::Untold,
                },
                Self::Weakened {
                    promised: also_promised,
                    now: also_now,
                    ..
                },
            ) => promised == also_promised && now == also_now,
            _ => false,
        }
    }

    /// Whether it may make those that call the function dearer.
    pub(super) fn is_dearer(&self) -> bool {
        match self {
            Self::Weakened { .. } | Self::OnlyUsual | Self::Exceeds { .. } | Self::Grew { .. } => {
                true
            }
            Self::StillExceeds
            | Self::LimitRaised { .. }
            | Self::LimitExceeded { .. }
            | Self::Leans(_)
            | Self::Unsettled(_)
            | Self::Strengthened { .. } => false,
        }
    }
}
