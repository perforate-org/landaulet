//! What a text is made of: the pieces that come again in it most often.
//!
//! The letters of a text say little by themselves. What makes a parser slow is a mark that it knows,
//! as the start of a comment, again and again, and a driver that makes texts of such marks shows
//! which there are.

use std::collections::BTreeMap;

use landaulet_protocol::Values;

/// The longest piece.
const LONGEST: usize = 10;
/// How many of each length to take.
const MOST: usize = 4;

/// The pieces of texts, the shortest first and of those as long the most frequent. None of other
/// sequences.
pub(super) fn of(texts: &[&Values]) -> Vec<String> {
    let letters = texts.iter().filter_map(|values| match values {
        Values::Text(text) => Some(text.chars().collect::<Vec<_>>()),
        Values::Integers(_) | Values::Numbers(_) | Values::Ranks(_) => None,
    });
    let texts: Vec<_> = letters.collect();
    (1..=LONGEST)
        .flat_map(|length| most_frequent(&texts, length))
        .collect()
}

fn most_frequent(texts: &[Vec<char>], length: usize) -> Vec<String> {
    let mut counts: BTreeMap<Vec<char>, Seen<'_>> = BTreeMap::new();
    for piece in texts.iter().flat_map(|text| text.windows(length)) {
        if !is_again(piece) {
            let seen = counts
                .entry(turned(piece))
                .or_insert(Seen { piece, count: 0 });
            seen.count = seen.count.saturating_add(1);
        }
    }
    let mut seen: Vec<_> = counts.into_values().collect();
    seen.sort_by_key(|seen| std::cmp::Reverse(seen.count));
    let most = seen.into_iter().take(MOST);
    most.map(|seen| seen.piece.iter().collect()).collect()
}

/// A piece as it was first seen, and how often it or the same turned round was.
struct Seen<'a> {
    piece: &'a [char],
    count: usize,
}

/// The first in order of all that say the same when they come again and again, as `ab` and `ba` do.
fn turned(piece: &[char]) -> Vec<char> {
    let turns = (0..piece.len()).map(|by| {
        let mut turned = piece.to_vec();
        turned.rotate_left(by);
        turned
    });
    turns.min().unwrap_or_default()
}

/// Whether it is a shorter one again and again.
fn is_again(piece: &[char]) -> bool {
    let shorter = (1..piece.len()).filter(|length| piece.len().is_multiple_of(*length));
    let mut shorter = shorter.map(|length| piece.iter().skip(length).zip(piece));
    shorter.any(|mut pairs| pairs.all(|(a, b)| a == b))
}

#[cfg(test)]
mod tests {
    use landaulet_protocol::Values;

    use super::of;

    #[test]
    fn a_piece_is_told_once_however_it_is_turned() {
        let text = Values::Text("abababab".to_owned());
        let pieces = of(&[&text]);
        let short: Vec<_> = pieces.iter().filter(|it| it.len() < 3).collect();
        assert_eq!(short, ["a", "b", "ab"]);
        assert!(!pieces.contains(&"abab".to_owned()));
    }

    #[test]
    fn marks_are_found_among_other_letters() {
        let text = Values::Text("x <?y z<?q a<?y <?y".to_owned());
        assert!(of(&[&text]).contains(&"<?".to_owned()));
        assert!(of(&[&text]).contains(&"<?y".to_owned()));
        assert!(of(&[&Values::Integers(vec![1, 1])]).is_empty());
    }
}
