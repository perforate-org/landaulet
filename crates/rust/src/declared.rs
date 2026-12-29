//! The declaration that the attribute leaves beside a function.

/// A constant's name in a declaration, and its value.
type Named = (&'static str, fn() -> f64);

/// The cost that a function declares, as written.
#[derive(Clone, Copy, Debug)]
pub struct Declared {
    name: &'static str,
    cost: &'static str,
    constants: &'static [Named],
    code: Option<&'static str>,
}

impl Declared {
    /// A declaration for a function that cannot have the attribute, in the same words:
    /// `Declared::new("Vec::push", "amortized: 1, worst: n")`.
    #[must_use]
    pub const fn new(name: &'static str, cost: &'static str) -> Self {
        Self {
            name,
            cost,
            constants: &[],
            code: None,
        }
    }

    /// The declaration with the values of the constants in it, each by its name there.
    #[must_use]
    pub const fn with(self, constants: &'static [Named]) -> Self {
        Self { constants, ..self }
    }

    /// The declaration with the code of the function.
    #[must_use]
    pub const fn written(self, code: &'static str) -> Self {
        Self {
            code: Some(code),
            ..self
        }
    }

    /// The function's name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The declaration as written.
    #[must_use]
    pub const fn cost(&self) -> &'static str {
        self.cost
    }

    /// The code of the function, if it has the attribute.
    #[must_use]
    pub const fn code(&self) -> Option<&'static str> {
        self.code
    }

    /// The value of a constant in it.
    #[must_use]
    pub fn constant(&self, name: &str) -> Option<f64> {
        let known = self.constants.iter().find(|(known, _)| *known == name);
        known.map(|(_, value)| value())
    }

    #[cfg(feature = "std")]
    pub(crate) fn read(&self) -> landaulet_protocol::Declared {
        let constants = self.constants.iter();
        let constants = constants.map(|(name, value)| ((*name).to_owned(), value()));
        landaulet_protocol::Declared::new(self.cost, constants)
    }
}

/// A number that a declaration can name.
pub trait Constant {
    /// Its value.
    fn value(self) -> f64;
}

impl Constant for f64 {
    fn value(self) -> f64 {
        self
    }
}

macro_rules! constant {
    ($($number:ty)*) => {$(
        impl Constant for $number {
            #[expect(
                clippy::as_conversions,
                clippy::cast_precision_loss,
                reason = "a size past 2^53 cannot be measured"
            )]
            fn value(self) -> f64 {
                self as f64
            }
        }
    )*};
}

constant!(usize u64 i64 isize);

macro_rules! small_constant {
    ($($number:ty)*) => {$(
        impl Constant for $number {
            fn value(self) -> f64 {
                f64::from(self)
            }
        }
    )*};
}

small_constant!(u8 u16 u32 i8 i16 i32 f32);
