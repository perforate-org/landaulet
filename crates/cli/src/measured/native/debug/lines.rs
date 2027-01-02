//! Which lines of a program's text its instructions are made from.

use std::path::Path;

use addr2line::{Context, Location};

use super::entries::{Bytes, Sections};

/// Parts of the paths of files that are not the program's own: the standard library, crates from
/// elsewhere, and the driver.
const ELSEWHERE: [&str; 8] = [
    "/rustc/",
    "/library/",
    "/.cargo/",
    "/rustlib/",
    "landaulet/crates/rust/src/",
    "/usr/include/",
    "/usr/lib/",
    "/landaulet.h",
];

/// A line of a program's text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Line {
    /// From the directory that landaulet runs in, if it is there.
    pub(crate) file: String,
    pub(crate) number: u32,
    /// Whether what is meant is the line itself or something that it calls.
    pub(crate) by: By,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum By {
    Itself,
    /// A function that is not the program's own.
    Called,
}

/// For each list of an instruction and the calls that it was made in, the innermost line that is the
/// program's own.
pub(in crate::measured::native) fn lines(
    program: &[u8],
    places: &[&[u64]],
) -> Option<Vec<Option<Line>>> {
    let sections = Sections::read(program)?;
    let context = Context::from_dwarf(sections.dwarf()).ok()?;
    let here = std::env::current_dir().unwrap_or_default();
    let line = |within: &&[u64]| {
        let mut each = within.iter().enumerate();
        let mut line = each.find_map(|(at, address)| own(&context, *address, at))?;
        let within_here = Path::new(&line.file).strip_prefix(&here).ok();
        if let Some(file) = within_here.and_then(Path::to_str).map(str::to_owned) {
            line.file = file;
        }
        Some(line)
    };
    Some(places.iter().map(line).collect())
}

/// The line of the innermost function put in place there that is the program's own.
fn own(context: &Context<Bytes<'_>>, address: u64, outward: usize) -> Option<Line> {
    let mut frames = context.find_frames(address).skip_all_loads().ok()?;
    let mut by = if outward == 0 { By::Itself } else { By::Called };
    while let Some(frame) = frames.next().ok()? {
        if let Some(Location {
            file: Some(file),
            line: Some(number),
            ..
        }) = frame.location
            && !ELSEWHERE.iter().any(|it| file.contains(it))
            && number > 0
        {
            return Some(Line {
                file: file.to_owned(),
                number,
                by,
            });
        }
        by = By::Called;
    }
    None
}
