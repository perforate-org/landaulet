//! Counting heap allocations (`allocs`) and allocated bytes (`space`) with Valgrind DHAT.

use std::process::Command;

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Function, Part, Run};

/// Number of rounds for the shorter DHAT run (the longer run uses `2 * DHAT_ROUNDS`).
/// DHAT counts exact heap blocks/bytes without instruction jitter, so a small round count suffices.
const DHAT_ROUNDS: u32 = 2;

/// Target driver configuration for invoking DHAT.
pub(super) struct Target<'a> {
    pub(super) program: &'a str,
    pub(super) arguments: &'a [String],
    pub(super) copying: &'a str,
}

/// Cumulative heap bytes and blocks allocated during one DHAT run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeapCounts {
    bytes: u64,
    blocks: u64,
}

impl HeapCounts {
    /// Parses Valgrind DHAT's `Total: <bytes> bytes in <blocks> blocks` line from stderr.
    pub(super) fn from_stderr(stderr: &str) -> Option<Self> {
        let rest = stderr
            .lines()
            .find_map(|line| line.split_once("Total:").map(|(_, tail)| tail))?;
        let (bytes_str, after_bytes) = rest.split_once("bytes in")?;
        let (blocks_str, _) = after_bytes.split_once("blocks")?;
        let bytes = parse_grouped(bytes_str)?;
        let blocks = parse_grouped(blocks_str)?;
        Some(Self { bytes, blocks })
    }
}

fn parse_grouped(text: &str) -> Option<u64> {
    let cleaned: String = text.trim().chars().filter(|c| *c != ',').collect();
    cleaned.parse().ok()
}

/// Measures `(bytes_per_call, blocks_per_call)` for `function` at `sizes` using Valgrind DHAT.
pub(super) fn measure(
    target: &Target<'_>,
    function: &Function,
    sizes: &Sizes,
) -> Result<(f64, f64), String> {
    let short = DHAT_ROUNDS;
    let long = short.saturating_mul(2);
    let run_one = |part, rounds| {
        let run = Run::new(function.name(), Case::Average, part, rounds, sizes.clone());
        run_dhat(target, &run)
    };
    let fresh_short = run_one(Part::Fresh, short)?;
    let fresh_long = run_one(Part::Fresh, long)?;
    let work_short = run_one(Part::Work, short)?;
    let work_long = run_one(Part::Work, long)?;

    let divisor = f64::from(short);
    let bytes = ((float(work_long.bytes) - float(work_short.bytes))
        - (float(fresh_long.bytes) - float(fresh_short.bytes)))
        / divisor;
    let blocks = ((float(work_long.blocks) - float(work_short.blocks))
        - (float(fresh_long.blocks) - float(fresh_short.blocks)))
        / divisor;
    Ok((bytes.max(0.0), blocks.max(0.0)))
}

fn run_dhat(target: &Target<'_>, run: &Run) -> Result<HeapCounts, String> {
    let args = run.to_args();
    let output = Command::new("valgrind")
        .args(["--tool=dhat", "--dhat-out-file=/dev/null"])
        .arg(target.program)
        .args(target.arguments)
        .args(&args)
        .env("GLIBC_TUNABLES", target.copying)
        .env("PYTHONHASHSEED", "0")
        .env("GODEBUG", "asyncpreemptoff=1")
        .env("GOMAXPROCS", "1")
        .env("GOGC", "off")
        .output()
        .map_err(|error| format!("`valgrind --tool=dhat` does not start: {error}"))?;
    let said = String::from_utf8_lossy(&output.stderr);
    let failed = || format!("`dhat {}` failed: {said}", args.join(" "));
    HeapCounts::from_stderr(&said)
        .filter(|_| output.status.success())
        .ok_or_else(failed)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "heap counts past 2^53 would exceed addressable memory"
)]
fn float(count: u64) -> f64 {
    count as f64
}

#[cfg(test)]
mod tests {
    use super::HeapCounts;

    #[test]
    fn parses_dhat_total_bytes_and_blocks() {
        let stderr = "==178386== DHAT, a dynamic heap analysis tool\n\
            ==178386== Total:     263,865 bytes in 1,049 blocks\n\
            ==178386== At t-gmax: 177,886 bytes in 716 blocks\n";
        assert_eq!(
            HeapCounts::from_stderr(stderr),
            Some(HeapCounts {
                bytes: 263_865,
                blocks: 1_049,
            })
        );
        assert_eq!(HeapCounts::from_stderr("no total line"), None);
    }
}
