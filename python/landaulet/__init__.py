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
        self,
        target: Callable[..., Any],
        rounds: int,
        arguments: tuple[Any, ...],
        given: Given | None = None,
    ) -> None:
        fresh = self.fresh
        if given is not None:
            for _ in range(rounds):
                fresh(*arguments)
                target(*replaced(self.function, arguments, given))
            return
        for _ in range(rounds):
            fresh(*arguments)
            target(*arguments)

    def run(
        self, case: str, part: str, rounds: int, sizes: Sizes, given: Given | None = None
    ) -> None:
        arguments = self._build_input(case, sizes)
        # When the collector runs depends on everything allocated before.
        gc.disable()
        self._loop(self._target(part, arguments), rounds, arguments, given)

    def run_marked(
        self, case: str, part: str, rounds: int, sizes: Sizes, given: Given | None = None
    ) -> None:
        arguments = self._build_input(case, sizes)
        gc.disable()
        boundary = getattr(os, "getsid", None)
        if boundary is not None:
            boundary(0)
        self._loop(self._target(part, arguments), rounds, arguments, given)
        if boundary is not None:
            boundary(0)

    def count(
        self, case: str, part: str, rounds: int, sizes: Sizes, given: Given | None = None
    ) -> dict[str, Any]:
        arguments = self._build_input(case, sizes)
        gc.disable()
        target = each_alone(self._target(part, arguments))
        # An input that the function was not made for may keep it busy forever.
        most = None if given is None else _MOST_STEPS
        instructions, metrics = count_run(
            lambda: self._loop(target, rounds, arguments, given), most
        )
        payload: dict[str, Any] = {"instructions": instructions}
        if metrics:
            payload["metrics"] = metrics
        return payload

    def given(self, case: str, sizes: Sizes) -> Given:
        """The sequences in what the function is given."""
        arguments = self._build_input(case, sizes)
        self.fresh(*arguments)
        return read(self.function, arguments)

    def observe(self, case: str, part: str, sizes: Sizes) -> Mapping[str, Any]:
        """The calls within one call of the function."""
        arguments = self._build_input(case, sizes)
        gc.disable()
        target = self._target(part, arguments)
        return observe(lambda: self.fresh(*arguments), lambda: target(*arguments))


# The most steps to count of a call on an input that the driver did not make.
_MOST_STEPS = 3_000_000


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
    ) -> tuple[Bench, str, str, int, Sizes, Given | None]:
        given = None
        if arguments[-2:-1] == ["with"]:
            given = json.loads(arguments[-1])
            arguments = arguments[:-2]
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
                named = {size: float(value) for size, _, value in pairs}
                return self._benches[name], case, part, int(rounds), named, given
            case _:
                raise SystemExit(
                    "expected `run <function> <average|worst|amortized> <fresh|work> <rounds> "
                    "[<size>=<value> ...] [with <JSON>]`, `count ...`, `observe ...`, `given ...`, "
                    "`counts`, `batch`, or `describe`"
                )

    def _run_batch(self, lines: Iterable[str]) -> None:
        plan = [
            self._parse_run(json.loads(stripped))
            for line in lines
            if (stripped := line.strip())
        ]
        for bench, case, part, rounds, sizes, given in plan:
            bench.run_marked(case, part, rounds, sizes, given)

    def _count_each(self, lines: Iterable[str]) -> Iterable[str]:
        """What each run counts, or null for one that fails."""
        for line in filter(str.strip, lines):
            bench, *run = self._parse_run(json.loads(line))
            try:
                yield json.dumps(bench.count(*run)) + "\n"
            except (Exception, TooLong):
                yield "null\n"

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
            described["counter"] = described["observer"] = described["giver"] = name
        return json.dumps(described)

    def _tell(self, command: str, arguments: list[str]) -> Mapping[str, Any]:
        bench, case, part, rounds, sizes, given = self._parse_run(arguments)
        if command == "count":
            return bench.count(case, part, rounds, sizes, given)
        if command == "observe":
            return bench.observe(case, part, sizes)
        return bench.given(case, sizes)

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
            case ["counts"]:
                lines = sys.stdin if batch_input is None else batch_input
                return "".join(self._count_each(lines))
            case [("count" | "observe" | "given") as command, *rest]:
                return json.dumps(self._tell(command, ["run", *rest])) + "\n"
            case _:
                bench, *run = self._parse_run(arguments)
                bench.run(*run)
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
    TooLong,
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
from landaulet.sequences import Given, read, replaced  # noqa: E402
