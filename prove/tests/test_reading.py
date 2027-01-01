"""Whether what is read from the MIR does what the compiled program does, and takes as many steps."""

from __future__ import annotations

import json
import pathlib
import random
import re
import subprocess
import tempfile
import unittest
from trace import Endless, Long, Runner, Stopped, _input, copied
from typing import Any

from helping import SOURCE, TEXT, mir

from values import Slice, element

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

LEFT_OUT = {"even", "odd", "joined", "Counter"}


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


def written(type_: str, value: Any) -> str:
    if not isinstance(value, Slice):
        return json.dumps(value)
    mutable = "mut " if "mut" in type_ else ""
    return f"&{mutable}Vec::<{element(type_)}>::from({json.dumps(value.items)})[..]"


def read_runs(functions: dict[str, mir.Function]) -> tuple[list[str], list[str]]:
    """Calls in Rust, and what each comes to by what was read."""
    calls, expected = [], []
    for name, function in functions.items():
        chance = random.Random(7)
        for at in range(0 if name in LEFT_OUT else 30):
            types = [function.types[it] for it in function.args]
            args = [_input(it, chance, 9 if at < 20 else 40) for it in types]
            runner = Runner(functions, name, 5000)
            try:
                result = json.dumps(runner.call(name, copied(args))).replace("[]", "()")
            except Stopped:
                result = "panic"
            except (Endless, Long):
                continue
            given = ", ".join(map(written, types, args))
            calls.append(f'run(|| format!("{{:?}}", {name}({given})));')
            expected.append(f"{result} {runner.steps}")
    return calls, expected


class Reading(unittest.TestCase):
    def test_runs_are_those_of_the_program(self) -> None:
        calls, expected = read_runs(mir.read(TEXT)[0])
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
