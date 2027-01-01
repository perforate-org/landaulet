"""Finds every way through a piece of a function, for any state at its start, as z3 terms."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from dataclasses import dataclass
from typing import Any

import z3

import library
from mir import BITS, START, Function
from values import Range, Slice, Unsupported, sized
from walk import Dead, Way

# What is known of the number that a function returns, given its arguments.
Facts = Callable[[str, list[Any], Any], list[Any]]


class Unknowns:
    """z3 terms, of which ``where`` tells what holds on the way.

    ``choices`` are the sides to take first. Where more are needed it takes one that can be, and
    keeps the other in ``others``.
    """

    def __init__(self, label: str, where: list[Any], choices: list[bool], facts: Facts) -> None:
        self.where = where
        self.others: list[list[bool]] = []
        self.ends: list[tuple[Way, list[Any]]] = []
        self._label, self._facts, self._made = label, facts, 0
        self._choices, self._taken = choices, []

    def choose(self, way: Way, condition: Any) -> bool:
        condition = z3.simplify(condition)
        if z3.is_true(condition) or z3.is_false(condition):
            return z3.is_true(condition)
        if len(self._taken) < len(self._choices):
            side = self._choices[len(self._taken)]
        else:
            side = self._can(condition)
            if side and self._can(z3.Not(condition)):
                self.others.append([*self._taken, False])
        self._taken.append(side)
        self.where.append(condition if side else z3.Not(condition))
        return side

    def _can(self, condition: Any) -> bool:
        solver = z3.Solver()
        solver.set("timeout", 300)
        solver.add(*self.where, condition)
        return solver.check() != z3.unsat

    def any(self, way: Way, type_: str) -> Any:
        """Anything that a value of this type can be."""
        if type_ == "()":
            return ()
        if type_ == "bool":
            return z3.Bool(self._name())
        if type_ in BITS:
            number = z3.Int(self._name())
            self.where += [number >= 0, number < 2 ** BITS[type_]]
            return number
        made, sizes = sized(type_) or (None, ())
        if made is None:
            raise Unsupported(f"the type `{type_}`")
        numbers = [self.any(way, "usize") for _ in sizes]
        if made is not Range:
            self.where.append(numbers[0] <= library.MOST)
        return made(*numbers)

    def _name(self) -> str:
        self._made += 1
        return f"{self._label}.{self._made}"

    def load(self, way: Way, slice_: Slice, at: Any, type_: str) -> Any:
        return self.any(way, type_)

    def store(self, slice_: Slice, at: Any, value: Any) -> None:
        """What is in a slice is not kept."""

    def times(self, way: Way, a: Any, b: Any, bits: int) -> Any:
        if isinstance(a, int) and isinstance(b, int):
            return a * b % 2**bits
        if self.choose(way, a * b < 2**bits):
            return a * b
        return self.any(way, next(it for it, size in BITS.items() if size == bits))

    def divide(self, way: Way, a: Any, b: Any, type_: str) -> tuple[Any, Any]:
        quotient, rest = self.any(way, type_), self.any(way, type_)
        self.where += [
            # The program has made sure that it does not divide by 0.
            a == b * quotient + rest,
            rest < b,
            # What follows from that, which z3 takes long to see.
            rest <= a,
            quotient <= a,
            z3.Implies(a >= b, rest <= a - b),
            z3.Implies(a < b, z3.And(rest == a, quotient == 0)),
            z3.Implies(b <= quotient, b * b <= a),
        ]
        return quotient, rest

    def call(self, way: Way, name: str, args: list[Any]) -> Any:
        # It may panic. Then the run ends here, and has cost no more than all that.
        ended = Way(way.function, way.functions, self, dict(way.state), way.steps, list(way.calls))
        self.ends.append((ended, list(self.where)))
        returned = self.any(way, way.functions[name].returns)
        self.where += self._facts(name, args, returned)
        return returned


@dataclass
class Piece:
    """A way through a piece, and what holds where it is taken."""

    way: Way
    where: list[Any]


def pieces(
    functions: dict[str, Function],
    function: Function,
    at: str,
    facts: Facts,
) -> tuple[dict[str, Any], list[Any], Iterator[Piece]]:
    """Any state there, what holds of it, and every way on from it."""
    start = Unknowns(at, [], [], facts)
    state = {it: start.any(None, function.types[it]) for it in function.needed(at)}
    known = list(start.where)

    def begin(choices: list[bool]) -> tuple[Way, Unknowns]:
        world = Unknowns(f"{at}'", list(known), choices, facts)
        return Way(function, functions, world, dict(state)), world

    return state, known, _ways(at, begin)


def _ways(at: str, begin: Callable[[list[bool]], tuple[Way, Unknowns]]) -> Iterator[Piece]:
    left: list[list[bool]] = [[]]
    ends: dict[str, Piece] = {}
    while left:
        way, world = begin(left.pop())
        try:
            way.go(at)
            # One that panics at once costs nothing, but for the entry.
            if any((way.to, way.returns, way.calls, at == START)):
                yield Piece(way, world.where)
        except Dead:
            pass
        left += world.others
        for ended, where in world.ends:
            ends.setdefault(repr((where, ended.calls)), Piece(ended, where))
    yield from ends.values()
