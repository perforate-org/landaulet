//! Running several driver runs in one Valgrind Callgrind process.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use landaulet_protocol::{Part, Run};

use super::events::Counts;
use super::trace::Trace;

/// What to extract from each Callgrind dump in a batch.
#[derive(Clone, Copy)]
pub(super) enum Detail {
    CountsOnly,
    WithTraces,
}

/// One measured run's event counts and optional trace.
pub(super) type Sample = (Counts, Option<Trace>);

/// Configuration for invoking a driver in `batch` mode under Callgrind.
pub(super) struct Target<'a> {
    pub(super) program: &'a str,
    pub(super) arguments: &'a [String],
    pub(super) marker: &'a str,
    pub(super) out: &'a Path,
    pub(super) copying: &'a str,
    pub(super) extra_args: &'a [&'static str],
}

/// Runs `runs` in a single `driver batch` process under Callgrind, separating them with
/// `--dump-before=<marker>` and `--zero-before=<marker>`. Each function is called once before them:
/// what it readies only the first time would be counted in one of the runs and not in the others.
///
/// Returns `Ok(None)` when the count of dumps does not match that of the runs (for instance, if the
/// measured code itself called the marker or the symbol was stripped), allowing the caller to fall
/// back to per-run measurement.
pub(super) fn run(
    target: &Target<'_>,
    runs: &[Run],
    detail: Detail,
) -> Result<Option<Vec<Sample>>, String> {
    if runs.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let mut all = first_calls(runs);
    let readied = all.len();
    all.extend_from_slice(runs);
    let payload = encode_runs(&all)?;
    let mut child = Command::new("valgrind")
        .args([
            "--tool=callgrind",
            "--dump-instr=yes",
            "--demangle=no",
            "--combine-dumps=yes",
        ])
        .args(target.extra_args)
        .arg(format!("--dump-before={}", target.marker))
        .arg(format!("--zero-before={}", target.marker))
        .arg(format!("--callgrind-out-file={}", target.out.display()))
        .arg(target.program)
        .args(target.arguments)
        .arg("batch")
        .env("GLIBC_TUNABLES", target.copying)
        .env("PYTHONHASHSEED", "0")
        .env("GODEBUG", "asyncpreemptoff=1")
        .env("GOMAXPROCS", "1")
        .env("GOGC", "off")
        .env("LD_BIND_NOW", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("`valgrind` does not start: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // Ignore broken pipe here so the child's exit status and stderr are reported below.
        _ = stdin.write_all(payload.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("`valgrind` failed: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`batch` failed: {said}"));
    }
    let text = std::fs::read(target.out).map_err(|error| error.to_string())?;
    let samples = parse_dumps(&String::from_utf8_lossy(&text), all.len(), detail);
    Ok(samples.map(|mut samples| samples.split_off(readied)))
}

/// One call of each function among some runs.
fn first_calls(runs: &[Run]) -> Vec<Run> {
    let mut seen = BTreeSet::new();
    let calls = runs.iter().filter(|run| run.part() == Part::Work);
    let first = calls.filter(|run| seen.insert(run.function()));
    first.map(|run| run.again(Part::Work, 1)).collect()
}

pub(super) fn encode_runs(runs: &[Run]) -> Result<String, String> {
    let mut lines = String::new();
    for run in runs {
        let line = serde_json::to_string(&run.to_args()).map_err(|error| error.to_string())?;
        lines.push_str(&line);
        lines.push('\n');
    }
    Ok(lines)
}

fn parse_dumps(text: &str, expected: usize, detail: Detail) -> Option<Vec<Sample>> {
    let sections: Vec<&str> = text
        .split("desc: Trigger: ")
        .skip(1)
        .filter(|section| section.starts_with("--dump-before="))
        .collect();
    // Each run calls the marker twice: before its rounds loop (dumping setup/build/teardown) and
    // right after its rounds loop (dumping the measured work).
    if sections.len() != expected.saturating_mul(2) {
        return None;
    }
    sections
        .into_iter()
        .skip(1)
        .step_by(2)
        .map(|section| parse_section(section, detail))
        .collect()
}

fn parse_section(section: &str, detail: Detail) -> Option<Sample> {
    let counts = Counts::from_dump(section)?;
    let trace = match detail {
        Detail::CountsOnly => None,
        Detail::WithTraces => Some(Trace::read(section)?),
    };
    Some((counts, trace))
}

#[cfg(test)]
mod tests {
    use landaulet_core::{Case, Sizes};
    use landaulet_protocol::{Part, Run};

    use super::{Detail, first_calls, parse_dumps};

    #[test]
    fn each_function_is_called_once_before_all() {
        let run = |name, part, rounds| {
            let sizes = Sizes::default();
            Run::new(name, Case::Average, part, rounds, sizes)
        };
        let runs = [
            run("a", Part::Fresh, 4),
            run("a", Part::Work, 4),
            run("a", Part::Work, 8),
            run("b", Part::Work, 2),
            run("c", Part::Fresh, 2),
        ];
        let first = [run("a", Part::Work, 1), run("b", Part::Work, 1)];
        assert_eq!(first_calls(&runs), first);
    }

    #[test]
    fn parses_combined_dump_sections_and_ignores_setup_and_shutdown() {
        let text = "# callgrind format\nversion: 1\n\
            desc: Trigger: --dump-before=mark\npositions: instr line\nevents: Ir\nsummary: 999\n\
            ob=(1) /a\nfn=(1) init\n0x10 1 999\ntotals: 999\n\n\
            desc: Trigger: --dump-before=mark\npositions: instr line\nevents: Ir\nsummary: 42\n\
            ob=(1) /a\nfn=(1) f\n0x20 2 42\ntotals: 42\n\n\
            desc: Trigger: --dump-before=mark\npositions: instr line\nevents: Ir\nsummary: 111\n\
            ob=(1) /a\nfn=(1) build\n0x15 1 111\ntotals: 111\n\n\
            desc: Trigger: --dump-before=mark\npositions: instr line\nevents: Ir\nsummary: 84\n\
            ob=(1) /a\nfn=(1) f\n0x20 2 84\ntotals: 84\n\n\
            desc: Trigger: Program termination\npositions: instr line\nevents: Ir\nsummary: 500\n\
            ob=(1) /a\nfn=(1) fini\n0x30 3 500\ntotals: 500\n";
        let dumps = parse_dumps(text, 2, Detail::WithTraces);
        let counts: Vec<u64> = dumps
            .as_ref()
            .map(|items| items.iter().map(|(c, _)| c.instructions()).collect())
            .unwrap_or_default();
        assert_eq!(counts, vec![42, 84]);
        assert!(
            dumps
                .as_ref()
                .is_some_and(|items| items.iter().all(|(_, trace)| trace.is_some()))
        );
        // Mismatched dump count signals fallback.
        assert!(parse_dumps(text, 3, Detail::CountsOnly).is_none());
    }
}
