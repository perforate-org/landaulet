//! What a function is given that can be put in its place.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The values of a sequence, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Values {
    /// Whole numbers.
    Integers(Vec<i64>),
    /// Other numbers.
    Numbers(Vec<f64>),
    /// Characters.
    Text(String),
    /// Anything else that can be sorted: for each, how many of those that the driver's own input
    /// has come before it. In another input, the rank stands for the one that has it there.
    Ranks(Vec<u32>),
}

/// The sequences in an input of a function, each by its name.
pub type Given = BTreeMap<String, Values>;

/// What a run puts into the input each time that it is readied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Instead {
    /// Other values for the sequences named, for a driver that knows what its inputs are made of.
    Values(Given),
    /// Bytes where they lie in memory, for one that does not.
    Bytes(#[serde(with = "hexadecimal")] Vec<Patch>),
}

/// Bytes to put into memory, and how to get there from where the input starts: so many bytes on, to
/// where what is there points, so many bytes on from there, and so forth. The last step only goes on.
/// As JSON, the bytes are a text with two hexadecimal digits for each: `[[8, 0], "00ff"]`.
pub type Patch = (Vec<u64>, Vec<u8>);

/// Patches with their bytes as text, which a driver reads far faster than a list of numbers.
mod hexadecimal {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Patch;

    pub(super) fn serialize<S: Serializer>(all: &[Patch], out: S) -> Result<S::Ok, S::Error> {
        let digit = |four: u8| char::from_digit(four.into(), 16).unwrap_or_default();
        let text = |bytes: &[u8]| -> String {
            let digits = bytes.iter().flat_map(|byte| [byte >> 4, byte & 0xf]);
            digits.map(digit).collect()
        };
        let all: Vec<_> = all.iter().map(|(way, it)| (way, text(it))).collect();
        all.serialize(out)
    }

    pub(super) fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Vec<Patch>, D::Error> {
        let all = Vec::<(Vec<u64>, String)>::deserialize(from)?;
        let all = all.into_iter().map(|(way, it)| Some((way, read(&it)?)));
        all.collect::<Option<_>>()
            .ok_or_else(|| D::Error::custom("expected two hexadecimal digits for each byte"))
    }

    fn read(text: &str) -> Option<Vec<u8>> {
        let digit = |it: &u8| u8::try_from(char::from(*it).to_digit(16)?).ok();
        let pairs = text.as_bytes().chunks(2).map(|pair| match pair {
            [high, low] => Some(digit(high)? << 4 | digit(low)?),
            _ => None,
        });
        pairs.collect()
    }
}
