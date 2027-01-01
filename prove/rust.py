"""Proves how many steps functions in Rust take at most: a program that ``landaulet prove`` runs.

It reads ``{"source": path, "only": name or null, "measured": {name: [orders]}}`` as JSON from standard
input. The source is a file in Rust, MIR as ``rustc --emit=mir`` writes it, or the directory of a
package. An order is a formula, as ``xs.len * log2(xs.len)``, and is looked for first. It prints for
each function one of

- ``{"proved": {"bound": formula}}``: it takes no more steps, for sizes of 1 or more. A step is the
  entry of a function or a turn of a loop;
- ``{"endless": {"input": text}}``: given this it never ends, which a run showed;
- ``{"unproved": {"tried": {formula: why not}}}``;
- ``{"unsupported": {"why": text}}``.

A program in any language, for any language, can be one.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import time
from concurrent.futures import Future, ProcessPoolExecutor
from pathlib import Path
from trace import Inputs, Trace, sample
from typing import Any

import mir
from mir import Function
from plan import plan, search
from prover import Prover
from rows import Proved
from values import Slice, Unsupported
from writing import written

# How long to look for the bound of one function.
SECONDS = float(os.environ.get("PROVE_SECONDS", "60"))

# Sums wrap in MIR like this, as they do in a release. Where they panic instead, a run is only shorter.
FLAGS = ["--emit=mir", "-Coverflow-checks=off", "-Cdebug-assertions=off"]

# Small runs show what coefficients have to be, larger ones which families cannot be.
INPUTS = [Inputs(60, 9, 3000), Inputs(12, 30, 3000), Inputs(12, 220, 6000, kept=0)]

Answer = dict[str, Any]


def emitted(source: Path) -> str:
    """The MIR of a source."""
    if source.suffix == ".mir":
        return source.read_text()
    with tempfile.TemporaryDirectory() as out:
        if source.is_dir():
            command = ["cargo", "rustc", "--quiet", "--lib", f"--target-dir={out}"]
            command += [f"--manifest-path={source / 'Cargo.toml'}", "--", *FLAGS]
        else:
            command = ["rustc", "--edition=2024", "--crate-type=lib", "--crate-name=source"]
            command += ["--cap-lints=allow", f"--out-dir={out}", *FLAGS, str(source)]
        if subprocess.run(command, stdout=sys.stderr, check=False).returncode:
            raise SystemExit(f"{source}: does not compile")
        # Cargo may leave that of other crates beside it, in `deps` as well: theirs was not asked for.
        found = sorted(Path(out).rglob("*.mir"), key=lambda it: it.stat().st_mtime)
        if not found:
            raise SystemExit(f"{source}: the compiler wrote no MIR")
        return found[-1].read_text()


def prove(
    functions: dict[str, Function], name: str, orders: list[str], known: dict[str, Proved]
) -> tuple[Answer, Proved | None]:
    until = time.monotonic() + SECONDS
    function = functions[name]
    try:
        traces = [it for inputs in INPUTS for it in sample(functions, name, inputs)]
        if endless := [it for it in traces if it.endless is not None]:
            return {"endless": {"input": _shown(function, endless)}}, None
        found, tried = search(Prover(functions, name, known, traces), plan(function, orders), until)
    except Unsupported as error:
        return {"unsupported": {"why": str(error)}}, None
    if found is None:
        return {"unproved": {"tried": tried}}, None
    return {"proved": {"bound": written(found.bound, found.base, function.called)}}, found


def _shown(function: Function, endless: list[Trace]) -> str:
    """The shortest input of those, by the names of the arguments."""

    def one(trace: Trace) -> str:
        values = [it.items if isinstance(it, Slice) else it for it in trace.endless or []]
        named = zip(map(function.called, function.args), values)
        return ", ".join(f"{name} = {json.dumps(value)}" for name, value in named)

    return min(map(one, endless), key=len)


def calls(functions: dict[str, Function], name: str) -> set[str]:
    """The functions among these that it calls, other than itself."""
    called = (re.match(r"_\d+ = ([\w:]+)\(", it) for it in functions[name].statements())
    return {it[1] for it in called if it and it[1] in functions} - {name}


def needed(functions: dict[str, Function], asked: list[str]) -> dict[str, set[str]]:
    """Those asked for and all that they lead to, each with what it calls."""
    needs: dict[str, set[str]] = {}
    left = list(asked)
    while left:
        name = left.pop()
        if name not in needs:
            needs[name] = calls(functions, name)
            left += needs[name]
    return needs


def prove_all(
    functions: dict[str, Function], asked: list[str], measured: dict[str, list[str]]
) -> dict[str, Answer]:
    """What can be said of each function, those that another calls before it."""
    needs = needed(functions, asked)
    answers: dict[str, Answer] = {}
    proved: dict[str, Proved] = {}

    def begin(name: str) -> Future[tuple[Answer, Proved | None]]:
        known = {it: proved[it] for it in needs[name] if it in proved}
        # A driver may name a function without the modules that it is in.
        orders = measured.get(name) or measured.get(name.split("::")[-1], [])
        return pool.submit(prove, functions, name, orders, known)

    with ProcessPoolExecutor() as pool:
        while ready := [it for it in needs if it not in answers and needs[it] <= set(answers)]:
            for name, running in [(it, begin(it)) for it in ready]:
                answers[name], found = running.result()
                proved |= {name: found} if found else {}
    rest = {"unsupported": {"why": "functions that call each other"}}
    return {it: answers.get(it, rest) for it in asked}


def main() -> None:
    asked = json.load(sys.stdin)
    functions, others = mir.read(emitted(Path(asked["source"])))
    only = asked.get("only")
    names = [it for it in functions if only in (None, it)]
    answers = prove_all(functions, names, asked.get("measured", {}))
    why = {"unsupported": {"why": "a method, a closure or a part of another function"}}
    answers |= {it: why for it in others if only in (None, it)}
    json.dump(answers, sys.stdout)


if __name__ == "__main__":
    main()
