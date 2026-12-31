//! Protocol conformance checks for any driver speaking the landaulet protocol.

use std::collections::BTreeSet;
use std::io::Write;
use std::process::Stdio;

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Counted, Description, Function, Given, Instead, Part, Run, Varying};
use serde::de::DeserializeOwned;

use crate::measured::count::Driver;
use crate::measured::seen::Observed;
use crate::outcome::Outcome;

/// One conformance check result.
struct Check {
    name: &'static str,
    status: CheckStatus,
}

enum CheckStatus {
    Ok(String),
    Skipped(String),
    Failed(String),
}

impl Check {
    fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            status: CheckStatus::Ok(detail.into()),
        }
    }

    fn skipped(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            status: CheckStatus::Skipped(detail.into()),
        }
    }

    fn failed(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            status: CheckStatus::Failed(detail.into()),
        }
    }

    fn is_failed(&self) -> bool {
        matches!(self.status, CheckStatus::Failed(_))
    }

    fn format_line(&self) -> String {
        match &self.status {
            CheckStatus::Ok(detail) => format!("  ok    {:<16} {detail}", self.name),
            CheckStatus::Skipped(detail) => format!("  skip  {:<16} {detail}", self.name),
            CheckStatus::Failed(detail) => format!("  FAIL  {:<16} {detail}", self.name),
        }
    }
}

/// Runs the protocol conformance suite against `driver` and prints a summary.
pub(crate) fn check(driver: &Driver) -> Outcome {
    let mut checks = Vec::new();
    let description = match driver.describe() {
        Ok(description) => {
            checks.push(check_description(&description));
            Some(description)
        }
        Err(error) => {
            checks.push(Check::failed("describe", error.to_string()));
            None
        }
    };
    if let Some(description) = &description {
        checks.push(check_run_average(driver, description));
        checks.push(check_run_extra_cases(driver, description));
        checks.push(check_batch(driver, description));
        checks.push(check_count(driver, description));
        checks.push(check_observe(driver, description));
        checks.push(check_given(driver, description));
    }
    checks.push(check_rejects_unknown_command(driver));
    checks.push(check_rejects_unknown_function(driver));
    for item in &checks {
        println!("{}", item.format_line());
    }
    if checks.iter().any(Check::is_failed) {
        Outcome::Broken
    } else {
        Outcome::Holds
    }
}

fn is_valid_language(language: &str) -> bool {
    !language.is_empty()
        && language
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

fn check_description(description: &Description) -> Check {
    let language = description.language();
    if !is_valid_language(language) {
        return Check::failed(
            "describe",
            format!("language `{language}` must be non-empty lowercase ASCII"),
        );
    }
    let functions = match description.declared() {
        Ok(functions) => functions,
        Err(error) => return Check::failed("describe", format!("invalid declaration: {error}")),
    };
    if functions.is_empty() {
        return Check::failed("describe", "driver declares no functions");
    }
    let mut seen = BTreeSet::new();
    for (function, _) in &functions {
        if !seen.insert(function.name()) {
            return Check::failed(
                "describe",
                format!("duplicate function name `{}`", function.name()),
            );
        }
        if function.rounds() == 0 {
            return Check::failed(
                "describe",
                format!("function `{}` has rounds = 0", function.name()),
            );
        }
    }
    Check::ok(
        "describe",
        format!("language={language}, {} function(s)", functions.len()),
    )
}

fn first_function_and_point(description: &Description) -> Option<(&Function, Sizes)> {
    let functions = description.declared().ok()?;
    let (function, _) = functions.into_iter().next()?;
    let point = function.points().next()?;
    Some((function, point))
}

fn invoke_run(driver: &Driver, run: &Run) -> Result<(), String> {
    let output = driver
        .command()
        .args(run.to_args())
        .output()
        .map_err(|error| format!("failed to spawn driver: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("exit {} ({})", output.status, stderr.trim()))
    }
}

fn check_run_average(driver: &Driver, description: &Description) -> Check {
    let Some((function, point)) = first_function_and_point(description) else {
        return Check::failed("run/average", "no function with input points found");
    };
    for part in [Part::Fresh, Part::Work] {
        let run = Run::new(function.name(), Case::Average, part, 1, point.clone());
        if let Err(error) = invoke_run(driver, &run) {
            return Check::failed(
                "run/average",
                format!("{} failed: {error}", function.name()),
            );
        }
    }
    Check::ok(
        "run/average",
        format!("{} (fresh & work, 1 round)", function.name()),
    )
}

fn check_run_extra_cases(driver: &Driver, description: &Description) -> Check {
    let Ok(functions) = description.declared() else {
        return Check::skipped("run/cases", "declarations unavailable");
    };
    let mut ran = Vec::new();
    if let Some((function, point)) = functions
        .iter()
        .find_map(|(f, _)| Some((*f, f.worst_points().next()?)))
    {
        let run = Run::new(function.name(), Case::Worst, Part::Work, 1, point);
        if let Err(error) = invoke_run(driver, &run) {
            return Check::failed(
                "run/cases",
                format!("worst {} failed: {error}", function.name()),
            );
        }
        ran.push(format!("worst:{}", function.name()));
    }
    if let Some((function, _)) = functions.iter().find(|(f, _)| f.rows().next().is_some()) {
        let run = Run::new(
            function.name(),
            Case::Amortized,
            Part::Work,
            1,
            Sizes::default(),
        );
        if let Err(error) = invoke_run(driver, &run) {
            return Check::failed(
                "run/cases",
                format!("amortized {} failed: {error}", function.name()),
            );
        }
        ran.push(format!("amortized:{}", function.name()));
    }
    if ran.is_empty() {
        Check::skipped("run/cases", "no worst or amortized cases declared")
    } else {
        Check::ok("run/cases", ran.join(", "))
    }
}

fn check_batch(driver: &Driver, description: &Description) -> Check {
    let Some(marker) = description.batch_marker() else {
        return Check::skipped("batch", "driver does not advertise batch_marker");
    };
    let Some((function, point)) = first_function_and_point(description) else {
        return Check::failed("batch", "no function with input points found");
    };
    let payload = [Part::Fresh, Part::Work]
        .into_iter()
        .map(|part| {
            let run = Run::new(function.name(), Case::Average, part, 1, point.clone());
            serde_json::to_string(&run.to_args())
        })
        .collect::<Result<Vec<_>, _>>();
    let Ok(lines) = payload else {
        return Check::failed("batch", "failed to serialize batch payload");
    };
    match run_batch_process(driver, &lines.join("\n")) {
        Ok(()) => Check::ok("batch", format!("marker={marker}")),
        Err(error) => Check::failed("batch", error),
    }
}

fn check_count(driver: &Driver, description: &Description) -> Check {
    let Some(counter) = description.counter() else {
        return Check::skipped("count", "driver does not advertise counter");
    };
    check_answer("count", driver, description, |counted: &Counted| {
        format!("counter={counter}, instructions={}", counted.instructions())
    })
}

fn check_observe(driver: &Driver, description: &Description) -> Check {
    let Some(observer) = description.observer() else {
        return Check::skipped("observe", "driver does not advertise observer");
    };
    check_answer("observe", driver, description, |observed: &Observed| {
        let calls = observed.calls().map_or_else(
            || "too many calls".to_owned(),
            |calls| format!("{} call(s)", calls.len()),
        );
        format!("observer={observer}, {calls}")
    })
}

/// Whether the driver tells what a function is given, and runs with the same put in its place.
fn check_given(driver: &Driver, description: &Description) -> Check {
    let Some(Varying::Giver(giver)) = description.varying() else {
        return Check::skipped("given", "driver does not advertise giver");
    };
    let Some((function, point)) = first_function_and_point(description) else {
        return Check::failed("given", "no function with input points found");
    };
    let run = Run::new(function.name(), Case::Average, Part::Work, 1, point);
    let given: Given = match driver.ask("given", &run.to_args()) {
        Ok(given) => given,
        Err(error) => return Check::failed("given", error),
    };
    let count = given.len();
    match driver
        .count_each(&[run.with(Some(Instead::Values(given)))])
        .as_deref()
    {
        Ok([Some(_)]) => Check::ok("given", format!("giver={giver}, {count} sequence(s)")),
        Ok(_) => Check::failed("given", "`counts` fails with the driver's own values"),
        Err(error) => Check::failed("given", error.clone()),
    }
}

/// Whether a command that takes the arguments of a run answers with a `T`.
fn check_answer<T: DeserializeOwned>(
    command: &'static str,
    driver: &Driver,
    description: &Description,
    told: impl Fn(&T) -> String,
) -> Check {
    let Some((function, point)) = first_function_and_point(description) else {
        return Check::failed(command, "no function with input points found");
    };
    let run = Run::new(function.name(), Case::Average, Part::Work, 1, point);
    match driver.ask(command, &run.to_args()) {
        Ok(answer) => Check::ok(command, told(&answer)),
        Err(error) => Check::failed(command, error),
    }
}

fn run_batch_process(driver: &Driver, stdin_text: &str) -> Result<(), String> {
    let mut child = driver
        .command()
        .arg("batch")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to spawn batch: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_text.as_bytes())
            .map_err(|error| format!("failed to write batch stdin: {error}"))?;
        stdin
            .write_all(b"\n")
            .map_err(|error| format!("failed to write batch newline: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("batch wait failed: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("exit {} ({})", output.status, stderr.trim()))
    }
}

fn check_rejects_unknown_command(driver: &Driver) -> Check {
    match driver
        .command()
        .arg("__landaulet_unknown_command__")
        .output()
    {
        Ok(output) if !output.status.success() => {
            Check::ok("error/command", "rejects unknown command")
        }
        Ok(_) => Check::failed("error/command", "accepted unknown command with exit 0"),
        Err(error) => Check::failed("error/command", format!("failed to spawn driver: {error}")),
    }
}

fn check_rejects_unknown_function(driver: &Driver) -> Check {
    let run = Run::new(
        "__landaulet_unknown_function__",
        Case::Average,
        Part::Work,
        1,
        Sizes::default(),
    );
    match invoke_run(driver, &run) {
        Err(_) => Check::ok("error/function", "rejects unknown function"),
        Ok(()) => Check::failed("error/function", "accepted unknown function with exit 0"),
    }
}

#[cfg(test)]
mod tests {
    use landaulet_core::Sizes;
    use landaulet_protocol::{Declared, Description, Function};

    use super::{CheckStatus, check_description};

    #[test]
    fn validates_well_formed_description() {
        let points = vec![
            [("n", 8.0)].into_iter().collect::<Sizes>(),
            [("n", 16.0)].into_iter().collect::<Sizes>(),
        ];
        let function = Function::new("demo", Declared::new("n", []), 4, &points, &[]);
        let description = Description::new("rust", vec![function]);
        assert!(matches!(
            check_description(&description).status,
            CheckStatus::Ok(_)
        ));
    }

    #[test]
    fn rejects_empty_or_uppercase_language() {
        let points = vec![[("n", 8.0)].into_iter().collect::<Sizes>()];
        let function = Function::new("demo", Declared::new("n", []), 4, &points, &[]);
        let description = Description::new("Rust", vec![function]);
        assert!(matches!(
            check_description(&description).status,
            CheckStatus::Failed(_)
        ));
    }
}
