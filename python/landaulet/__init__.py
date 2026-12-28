"""Declares what Python functions cost, and runs them for ``landaulet`` to measure.

::

    from landaulet import Suite, cost, doubling

    @cost("list.sort(x) + x * bisect.bisect_left(y)")
    def count(xs, ys): ...

    suite = Suite()
    suite.add(count, doubling("x", 64, 4096), lambda x: ...)

    if __name__ == "__main__":
        suite.main()

``landaulet measure -- python3 driver.py`` then measures it. The formulas are read by
``landaulet``, which says so when one of them is wrong.
"""

from __future__ import annotations

import gc
import json
import sys
from collections.abc import Callable, Iterable
from dataclasses import dataclass
from typing import Any

__all__ = ["Declared", "Suite", "at", "by", "cost", "doubling"]

Sizes = dict[str, float]


@dataclass(frozen=True)
class Declared:
    """The formulas that a function declares.

    Without ``worst``, the worst grows as the average does; ``"unknown"`` says that nobody knows.
    ``amortized`` is what each call costs at most when many are made in a row.
    """

    name: str
    average: str
    worst: str | None = None
    amortized: str | None = None

    def formulas(self) -> dict[str, str]:
        given = {"average": self.average, "worst": self.worst, "amortized": self.amortized}
        return {part: formula for part, formula in given.items() if formula is not None}


def cost(
    average: str,
    *,
    worst: str | None = None,
    amortized: str | None = None,
    name: str | None = None,
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Declares what a function costs. The function itself stays as it is."""

    def declare(function: Callable[..., Any]) -> Callable[..., Any]:
        shown = name or function.__qualname__
        function.__cost__ = Declared(shown, average, worst, amortized)  # type: ignore[attr-defined]
        return function

    return declare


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
class _Bench:
    declared: Declared
    call: Callable[..., Any]
    points: list[Sizes]
    build: Callable[..., tuple[Any, ...]]
    fresh: Callable[..., Any]
    worst_points: list[Sizes]
    worst_build: Callable[..., tuple[Any, ...]] | None
    rounds: int

    def describe(self) -> dict[str, Any]:
        return {
            "name": self.declared.name,
            **self.declared.formulas(),
            "rounds": self.rounds,
            "points": self.points,
            "worst_points": self.worst_points,
        }

    def run(self, case: str, part: str, rounds: int, sizes: Sizes) -> None:
        build = self.worst_build if case == "worst" and self.worst_build else self.build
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
    ) -> None:
        """Measures a function at ``points``.

        ``build`` is given the sizes by name and returns the function's arguments, once for a run.
        ``fresh`` is given the arguments before each call and may change them; what it costs is
        not counted. ``worst`` has the points and the arguments of the dearest inputs. A function
        without the ``cost`` decorator, such as a built-in one, is ``declared`` here.
        """
        declared = declared or getattr(function, "__cost__", None)
        if declared is None:
            raise ValueError(f"{function!r} declares no cost")
        worst_points, worst_build = worst or ([], None)
        self._benches[declared.name] = _Bench(
            declared, function, points, build, fresh, worst_points, worst_build, rounds
        )

    def answer(self, arguments: list[str]) -> str:
        """Does what the arguments ask for, and returns what to print."""
        match arguments:
            case ["describe"]:
                functions = [bench.describe() for bench in self._benches.values()]
                return json.dumps({"language": "python", "functions": functions})
            case ["run", name, ("average" | "worst") as case, ("fresh" | "work") as part, rounds, *sizes]:
                if name not in self._benches:
                    raise SystemExit(f"no function `{name}`")
                pairs = (size.partition("=") for size in sizes)
                given = {size: float(value) for size, _, value in pairs}
                self._benches[name].run(case, part, int(rounds), given)
                return ""
            case _:
                raise SystemExit(
                    "expected `run <function> <average|worst> <fresh|work> <rounds> "
                    "[<size>=<value> ...]` or `describe`"
                )

    def main(self) -> None:
        """Does what the program's arguments ask for."""
        sys.stdout.write(self.answer(sys.argv[1:]))
