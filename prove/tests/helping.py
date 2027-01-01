"""What the tests share: the functions that they ask about, and runs of these."""

from __future__ import annotations

import math
import pathlib
import re
import sys
from collections.abc import Mapping
from typing import Any

HERE = pathlib.Path(__file__).parent
sys.path.insert(0, str(HERE.parent))

from trace import Inputs, sample

import rust
from program import Program

SOURCE = HERE / "functions.rs"
STRUCTS = HERE / "structs.rs"


def read(source: pathlib.Path) -> Program:
    return rust.program(source)


def prove(
    program: Program, names: list[str], measured: dict[str, list[str]] | None = None
) -> dict[str, Any]:
    return rust.prove_all(program, names, measured or {})


def value(formula: str, sizes: Mapping[str, int]) -> float:
    """What a formula that the prover wrote comes to."""
    for name, size in sorted(sizes.items(), key=lambda it: -len(it[0])):
        formula = re.sub(rf"(?<![\w.]){re.escape(name)}(?![\w.])", str(size), formula)
    return eval(formula.replace("^", "**"), {"log2": math.log2, "sqrt": math.sqrt})


def over(program: Program, name: str, bound: str) -> list[str]:
    """The runs that took more than they can by this bound: there are none if it is right."""
    function = program.functions[name]
    found = []
    inputs = [Inputs(200, 9, 20_000, kept=0), Inputs(60, 50, 20_000, kept=0)]
    for trace in [it for each in inputs for it in sample(program, name, each)]:
        sizes = {function.called(it): size for it, size in trace.sizes.items()}
        if min(sizes.values(), default=1) >= 1 and trace.steps > value(bound, sizes) + 1e-6:
            found.append(f"{trace.steps} steps for {sizes}")
    return found
