"""Declares what Python functions cost, and runs them for ``landaulet`` to measure.

::

    from landaulet import Suite, cost, doubling

    @cost("list.sort(x) + x * bisect_left(y)")
    def count(xs, ys): ...

    suite = Suite()
    suite.add(count, doubling("x", 64, 4096), lambda x: ...)

    if __name__ == "__main__":
        suite.main()

``landaulet measure -- python3 driver.py`` then measures it. The formulas are read by
``landaulet``, which says so when one of them is wrong.
"""

from __future__ import annotations

import functools
import gc
import json
import re
import sys
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass, field
from typing import Any

__all__ = ["Declared", "Row", "Suite", "at", "by", "cost", "doubling"]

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
        for constant in _CONSTANT.findall(declared):
            first, *rest = constant.split(".")
            known = getattr(function, "__globals__", {})
            if first not in known:
                raise NameError(f"the cost of {function.__qualname__}: no constant `{constant}`")
            constants[constant] = functools.reduce(getattr, rest, known[first])
        shown = name or function.__qualname__
        function.__cost__ = Declared(shown, declared, constants)  # type: ignore[attr-defined]
        return function

    return declare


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


@dataclass(frozen=True)
class _Bench:
    declared: Declared
    call: Callable[..., Any]
    points: list[Sizes]
    build: Callable[..., tuple[Any, ...]]
    fresh: Callable[..., Any]
    worst_points: list[Sizes]
    worst_build: Callable[..., tuple[Any, ...]] | None
    rounds: int
    row: Row | None

    def describe(self) -> dict[str, Any]:
        return {
            **self.declared.describe(),
            "rounds": self.rounds,
            "points": self.points,
            "worst_points": self.worst_points,
            "row": self.row and {"size": self.row.size, "calls": self.row.calls},
        }

    def run(self, case: str, part: str, rounds: int, sizes: Sizes) -> None:
        build = self.build
        if case == "worst" and self.worst_build:
            build = self.worst_build
        elif case == "amortized" and self.row:
            build = self.row.empty
        arguments = build(**{name: _whole(size) for name, size in sizes.items()})
        # When the collector runs depends on everything allocated before.
        gc.disable()
        fresh, call = self.fresh, self.call
        if part == "work":
            for _ in range(rounds):
                fresh(*arguments)
                call(*arguments)
        else:
            for _ in range(rounds):
                fresh(*arguments)
                _nothing(*arguments)


def _nothing(*_arguments: Any) -> None:
    """What a round that only readies the input calls: calling is no work of the function's."""


def _whole(size: float) -> float:
    return int(size) if float(size).is_integer() else size


class Suite:
    """The functions of a driver."""

    def __init__(self) -> None:
        self._benches: dict[str, _Bench] = {}

    def add(
        self,
        function: Callable[..., Any],
        points: list[Sizes],
        build: Callable[..., tuple[Any, ...]],
        *,
        declared: Declared | None = None,
        fresh: Callable[..., Any] = _nothing,
        worst: tuple[list[Sizes], Callable[..., tuple[Any, ...]]] | None = None,
        rounds: int = 256,
        in_a_row: Row | None = None,
    ) -> None:
        """Measures a function at ``points``.

        ``build`` is given the sizes by name and returns the function's arguments, once for a run.
        ``fresh`` is given the arguments before each call and may change them; what it costs is
        not counted. ``worst`` has the points and the arguments of the dearest inputs.
        ``in_a_row`` says how to call it many times, each on what the one before left. A function
        without the ``cost`` decorator, such as a built-in one, is ``declared`` here.
        """
        declared = declared or getattr(function, "__cost__", None)
        if declared is None:
            raise ValueError(f"{function!r} declares no cost")
        worst_points, worst_build = worst or ([], None)
        self._benches[declared.name] = _Bench(
            declared, function, points, build, fresh, worst_points, worst_build, rounds, in_a_row
        )

    def answer(self, arguments: list[str]) -> str:
        """Does what the arguments ask for, and returns what to print."""
        match arguments:
            case ["describe"]:
                functions = [bench.describe() for bench in self._benches.values()]
                return json.dumps({"language": "python", "functions": functions})
            case ["run", name, ("average" | "worst" | "amortized") as case, ("fresh" | "work") as part, rounds, *sizes]:
                if name not in self._benches:
                    raise SystemExit(f"no function `{name}`")
                pairs = (size.partition("=") for size in sizes)
                given = {size: float(value) for size, _, value in pairs}
                self._benches[name].run(case, part, int(rounds), given)
                return ""
            case _:
                raise SystemExit(
                    "expected `run <function> <average|worst|amortized> <fresh|work> <rounds> "
                    "[<size>=<value> ...]` or `describe`"
                )

    def main(self) -> None:
        """Does what the program's arguments ask for."""
        sys.stdout.write(self.answer(sys.argv[1:]))
