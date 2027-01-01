"""Whether what is read from the MIR does what the compiled program does, and takes as many steps."""

from __future__ import annotations

import json
import math
import pathlib
import random
import re
import subprocess
import tempfile
import unittest
from trace import Inputs, run
from typing import Any

from helping import SOURCE, read

from kinds import Type
from program import Program

MAIN = """
static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn step_() { STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
fn run(call: impl FnOnce() -> String + std::panic::UnwindSafe) {
    STEPS.store(0, std::sync::atomic::Ordering::Relaxed);
    let out = std::panic::catch_unwind(call).unwrap_or("panic".into());
    println!("{out} {STEPS:?}");
}
fn main() { std::panic::set_hook(Box::new(|_| {})); CALLS }
"""

# What is given is not known in full, or is not a function.
LEFT_OUT = {"joined", "Counter"}


def counting(source: str) -> str:
    """The source with a counter at each entry and turn of a loop."""
    source = re.sub(
        r"^( *)for (.*) in (.*) \{$",
        r"\1step_(); for \2 in \3 { step_();",
        source,
        flags=re.MULTILINE,
    )
    source = re.sub(
        r"^( *)while (.*) \{$", r"\1while { step_(); \2 } {", source, flags=re.MULTILINE
    )
    return re.sub(r"^(pub fn .*\{)$", r"\1 step_();", source, flags=re.MULTILINE).replace(
        "//!", "//"
    )


def written(type_: Type, value: Any) -> str:
    if not isinstance(value, list):
        return json.dumps(value)
    mutable = "mut " if type_.name == "&mut" else ""
    return f"&{mutable}Vec::<{type_.behind.args[0]}>::from({json.dumps(value)})[..]"


def read_runs(program: Program) -> tuple[list[str], list[str]]:
    """Calls in Rust, and what each comes to by what was read."""
    calls, expected = [], []
    for name in sorted(program.functions.keys() - LEFT_OUT):
        if "<impl" in name:
            continue
        function, chance = program.functions[name], random.Random(7)
        for at in range(30):
            given = Inputs(1, 9 if at < 20 else 40, 5000)
            trace = run(program, name, given, chance, math.inf)
            if trace.returned is None:
                continue
            args = (
                written(of, it) for of, it in zip(function.given, trace.given.values(), strict=True)
            )
            result = json.dumps(trace.returned) if trace.returned != () else "()"
            calls.append(f'run(|| format!("{{:?}}", {name}({", ".join(args)})));')
            expected.append(f"{result} {trace.steps}".replace('"panic"', "panic"))
    return calls, expected


class Reading(unittest.TestCase):
    def test_runs_are_those_of_the_program(self) -> None:
        calls, expected = read_runs(read(SOURCE))
        with tempfile.TemporaryDirectory() as out:
            source = pathlib.Path(out, "counting.rs")
            source.write_text(
                counting(SOURCE.read_text()) + MAIN.replace("CALLS", "\n".join(calls))
            )
            program = str(source.with_suffix(""))
            command = ["rustc", "--edition=2024", "-Awarnings", "-Coverflow-checks=off"]
            subprocess.run([*command, "-o", program, str(source)], check=True)
            ran = subprocess.run([program], capture_output=True, text=True, check=True, timeout=60)
        self.assertGreater(len(expected), 300)
        self.assertEqual(ran.stdout.splitlines(), expected)


if __name__ == "__main__":
    unittest.main()
