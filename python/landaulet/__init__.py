"""Declares what Python functions cost, and runs them for ``landaulet`` to measure.

::

    from landaulet import Bench, Inputs, Suite, cost, doubling

    @cost("list.sort(x) + x * bisect_left(y)")
    def count(xs, ys): ...

    suite = Suite()
    suite.add(Bench(count, Inputs(doubling("x", 64, 4096), lambda x: ...)))

    if __name__ == "__main__":
        suite.main()

``landaulet measure -- python3 driver.py`` then measures it. The formulas are read by
``landaulet``, which says so when one of them is wrong.
"""

from __future__ import annotations

import functools
import gc
import inspect
import json
import os
import re
import sys
from collections.abc import Callable, Iterable, Mapping
from dataclasses import KW_ONLY, dataclass, field
from typing import Any

__all__ = [
    "Bench",
    "Declared",
    "Inputs",
    "Row",
    "Suite",
    "at",
    "by",
    "cost",
    "doubling",
    "from_parametrize",
    "from_pedantic",
    "node",
    "parametrize_points",
    "state",
    "useful",
]

Sizes = dict[str, float]


@dataclass(frozen=True)
class Declared:
    """What a function declares that it costs: ``"if n <= FEW { n } else { log(n) }, worst: n"``.

    ``landaulet`` has one way to write it for every language: see its README. A name in capitals,
    also after a dot, is a constant, whose value ``constants`` gives.
    """

    name: str
    cost: str
    constants: Mapping[str, float] = field(default_factory=dict)

    def describe(self) -> dict[str, Any]:
        return {"name": self.name, "cost": self.cost, "constants": dict(self.constants)}


def cost(
    declared: str, *, name: str | None = None
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Declares what a function costs. The function itself stays as it is.

    Constants are looked up in the function's module when the function is defined.
    """

    def declare(function: Callable[..., Any]) -> Callable[..., Any]:
        constants = {}
        for constant in _CONSTANT.findall(_QUOTED.sub("", declared)):
            first, *rest = constant.split(".")
            known = getattr(function, "__globals__", {})
            if first not in known:
                raise NameError(f"the cost of {function.__qualname__}: no constant `{constant}`")
            constants[constant] = functools.reduce(getattr, rest, known[first])
        shown = name or function.__qualname__
        function.__cost__ = Declared(shown, declared, constants)  # type: ignore[attr-defined]
        return function

    return declare


# Why a function is kept: `keep(list.index): "..."`.
_QUOTED = re.compile(r'"(?:[^"\\]|\\.)*"')
# A name whose part after the last dot is in capitals.
_CONSTANT = re.compile(r"(?<![\w.])(?:[^\W\d]\w*\.)*[A-Z_][A-Z0-9_]*(?![\w.(])")


def at(name: str, values: Iterable[float]) -> list[Sizes]:
    """One size at each of the values given."""
    return [{name: value} for value in values]


def doubling(name: str, start: int, stop: int) -> list[Sizes]:
    """One size, doubled from ``start`` for as long as it is no more than ``stop``."""
    if start < 1:
        raise ValueError("a size that is doubled starts at 1 or more")
    values = []
    while start <= stop:
        values.append(start)
        start *= 2
    return at(name, values)


def by(first: list[Sizes], second: list[Sizes]) -> list[Sizes]:
    """Every input of the first with every one of the second, whose sizes have other names."""
    return [a | b for a in first for b in second]


@dataclass(frozen=True)
class Row:
    """Up to ``calls`` calls in a row, each of which adds one to ``size``.

    ``empty`` returns the arguments of the first. The function's ``fresh`` must ready the same
    whether or not the call was made.
    """

    size: str
    calls: int
    empty: Callable[[], tuple[Any, ...]]


def _nothing(*_arguments: Any) -> None:
    """What a round that only readies the input calls: calling is no work of the function's."""


_NOOPS: tuple[Callable[..., None], ...] = (
    lambda: None,
    lambda _a: None,
    lambda _a, _b: None,
    lambda _a, _b, _c: None,
    lambda _a, _b, _c, _d: None,
)


def _noop_for(arity: int) -> Callable[..., None]:
    return _NOOPS[arity] if arity < len(_NOOPS) else _nothing


@dataclass(frozen=True)
class Inputs:
    """Inputs of the sizes ``points``.

    ``build`` is given the sizes by name and returns the function's arguments, once for a run.
    """

    points: list[Sizes]
    build: Callable[..., tuple[Any, ...]]


@dataclass(frozen=True)
class Bench:
    """A function and how to measure it on its usual inputs.

    ``worst`` has its dearest inputs. ``fresh`` is given the arguments before each call and may
    change them; what it costs is not counted. ``in_a_row`` says how to call the function many
    times, each on what the one before left. A function without the ``cost`` decorator, such as a
    built-in one, is ``declared`` here.
    """

    function: Callable[..., Any]
    inputs: Inputs
    _: KW_ONLY
    declared: Declared | None = None
    worst: Inputs | None = None
    fresh: Callable[..., Any] = _nothing
    rounds: int = 256
    in_a_row: Row | None = None

    def cost(self) -> Declared:
        declared = self.declared or getattr(self.function, "__cost__", None)
        if declared is None:
            raise ValueError(f"{self.function!r} declares no cost")
        return declared

    def describe(self) -> dict[str, Any]:
        row = self.in_a_row
        return {
            **self.cost().describe(),
            "rounds": self.rounds,
            "points": self.inputs.points,
            "worst_points": self.worst.points if self.worst else [],
            "code": self._code(),
            "row": row and {"size": row.size, "calls": row.calls},
        }

    def _code(self) -> str | None:
        """How the function is written. None for a built-in one."""
        try:
            return inspect.getsource(self.function)
        except (OSError, TypeError):
            return None

    def _build_input(self, case: str, sizes: Sizes) -> tuple[Any, ...]:
        build = self.inputs.build
        if case == "worst" and self.worst:
            build = self.worst.build
        elif case == "amortized" and self.in_a_row:
            build = self.in_a_row.empty
        return build(**{name: _whole(size) for name, size in sizes.items()})

    def _target(self, part: str, arguments: tuple[Any, ...]) -> Callable[..., Any]:
        return self.function if part == "work" else _noop_for(len(arguments))

    def _loop(
        self, target: Callable[..., Any], rounds: int, arguments: tuple[Any, ...]
    ) -> None:
        fresh = self.fresh
        for _ in range(rounds):
            fresh(*arguments)
            target(*arguments)

    def run(self, case: str, part: str, rounds: int, sizes: Sizes) -> None:
        arguments = self._build_input(case, sizes)
        # When the collector runs depends on everything allocated before.
        gc.disable()
        self._loop(self._target(part, arguments), rounds, arguments)

    def run_marked(self, case: str, part: str, rounds: int, sizes: Sizes) -> None:
        arguments = self._build_input(case, sizes)
        gc.disable()
        boundary = getattr(os, "getsid", None)
        if boundary is not None:
            boundary(0)
        self._loop(self._target(part, arguments), rounds, arguments)
        if boundary is not None:
            boundary(0)


    def count(self, case: str, part: str, rounds: int, sizes: Sizes) -> dict[str, Any]:
        arguments = self._build_input(case, sizes)
        gc.disable()
        target = each_alone(self._target(part, arguments))
        instructions, metrics = count_run(lambda: self._loop(target, rounds, arguments))
        payload: dict[str, Any] = {"instructions": instructions}
        if metrics:
            payload["metrics"] = metrics
        return payload

    def observe(self, case: str, part: str, sizes: Sizes) -> Mapping[str, Any]:
        """The calls within one call of the function."""
        arguments = self._build_input(case, sizes)
        gc.disable()
        target = self._target(part, arguments)
        return observe(lambda: self.fresh(*arguments), lambda: target(*arguments))


def _whole(size: float) -> float:
    return int(size) if float(size).is_integer() else size


def _sources() -> list[str]:
    """The files of the modules read so far, whose change may change what a function costs."""
    files = (getattr(module, "__file__", None) for module in list(sys.modules.values()))
    return sorted({os.path.abspath(file) for file in files if file})


class Suite:
    """The functions of a driver."""

    def __init__(self) -> None:
        self._benches: dict[str, Bench] = {}

    def add(self, bench: Bench) -> None:
        self._benches[bench.cost().name] = bench

    def _parse_run(
        self, arguments: list[str]
    ) -> tuple[Bench, str, str, int, Sizes]:
        match arguments:
            case [
                "run",
                name,
                ("average" | "worst" | "amortized") as case,
                ("fresh" | "work") as part,
                rounds,
                *sizes,
            ]:
                if name not in self._benches:
                    raise SystemExit(f"no function `{name}`")
                pairs = (size.partition("=") for size in sizes)
                given = {size: float(value) for size, _, value in pairs}
                return self._benches[name], case, part, int(rounds), given
            case _:
                raise SystemExit(
                    "expected `run <function> <average|worst|amortized> <fresh|work> <rounds> "
                    "[<size>=<value> ...]`, `count ...`, `observe ...`, `batch`, or `describe`"
                )

    def _run_batch(self, lines: Iterable[str]) -> None:
        plan = [
            self._parse_run(json.loads(stripped))
            for line in lines
            if (stripped := line.strip())
        ]
        for bench, case, part, rounds, given in plan:
            bench.run_marked(case, part, rounds, given)

    def _describe(self) -> str:
        functions = [bench.describe() for bench in self._benches.values()]
        described: dict[str, Any] = {
            "language": "python",
            "functions": functions,
            "sources": _sources(),
        }
        if hasattr(os, "getsid"):
            described["batch_marker"] = "getsid"
        if (name := counter_name()) is not None:
            described["counter"] = described["observer"] = name
        return json.dumps(described)

    def answer(
        self, arguments: list[str], *, batch_input: Iterable[str] | None = None
    ) -> str:
        """Does what the arguments ask for, and returns what to print."""
        match arguments:
            case ["describe"]:
                return self._describe()
            case ["batch"]:
                self._run_batch(sys.stdin if batch_input is None else batch_input)
                return ""
            case ["count", *rest]:
                bench, case, part, rounds, given = self._parse_run(["run", *rest])
                return json.dumps(bench.count(case, part, rounds, given)) + "\n"
            case ["observe", *rest]:
                bench, case, part, _, given = self._parse_run(["run", *rest])
                return json.dumps(bench.observe(case, part, given)) + "\n"
            case _:
                bench, case, part, rounds, given = self._parse_run(arguments)
                bench.run(case, part, rounds, given)
                return ""

    def main(self) -> None:
        """Does what the program's arguments ask for."""
        sys.stdout.write(self.answer(sys.argv[1:]))


from landaulet.adapters import (  # noqa: E402
    from_parametrize,
    from_pedantic,
    parametrize_points,
)
from landaulet.counter import (  # noqa: E402
    count_run,
    counter_name,
    each_alone,
    ghost,
    is_counting,
    node,
    record,
    state,
    track_memory,
    useful,
)
from landaulet.observer import observe  # noqa: E402
