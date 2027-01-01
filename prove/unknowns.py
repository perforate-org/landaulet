"""Finds every way through a piece of a function, for any state at its start, as z3 terms."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from dataclasses import dataclass
from typing import Any

import z3

from carried import renewed
from frames import Frame, sizes
from function import START, Function
from lemmas import DIGITS
from memory import Memory
from program import Program
from structure import BITS, behind
from values import Made, Most, Number, Unsupported
from walk import Dead, Way

# What is known of what a function returns and writes, given its arguments.
Facts = Callable[[Function, Most, Callable[[], Most]], list[Any]]

# More ways than this through one piece take too long to look at.
MOST_WAYS = 400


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
        self._seen: set[str] = set()

    def fresh(self) -> str:
        self._made += 1
        return f"{self._label}.{self._made}"

    def number(self, name: str, least: int, most: int) -> Any:
        number = z3.Int(name)
        if name not in self._seen:
            self._seen.add(name)
            self.where += [number >= least, number <= most]
        return number

    def truth(self, name: str) -> Any:
        return z3.Bool(name)

    def bound(self, name: str, most: Number) -> None:
        self.where.append(z3.Int(name) <= most)

    def choose(self, condition: Any) -> bool:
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

    def larger(self, a: Number, b: Number) -> Number:
        if isinstance(a, int) and isinstance(b, int):
            return max(a, b)
        if a is b or isinstance(b, int) and b == 0:
            return a
        return b if isinstance(a, int) and a == 0 else z3.If(a >= b, a, b)

    def smaller(self, a: Number, b: Number) -> Number:
        return min(a, b) if isinstance(a, int) and isinstance(b, int) else z3.If(a <= b, a, b)

    def counted(self, value: Any) -> Most:
        if isinstance(value, bool):
            return {"": int(value)}
        if z3.is_bool(value):
            return {"": z3.If(value, 1, 0)}
        return {"": value}

    def digits(self, of: Number) -> Number:
        return max(of, 0).bit_length() if isinstance(of, int) else DIGITS(of)

    def product(self, a: Number, b: Number, type_: str) -> Number:
        if isinstance(a, int) and isinstance(b, int):
            return a * b % 2 ** BITS[type_]
        if self.choose(a * b < 2 ** BITS[type_]):
            return a * b
        return self._any(type_)

    def _any(self, type_: str) -> Any:
        return self.number(self.fresh(), 0, 2 ** BITS[type_] - 1)

    def parted(self, a: Number, b: Number, type_: str) -> tuple[Number, Number]:
        if isinstance(a, int) and isinstance(b, int) and b:
            return divmod(a, b)
        quotient, rest = self._any(type_), self._any(type_)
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

    def call(self, way: Way, function: Function, frame: Frame) -> Any:
        # It may panic. Then the run ends here, and has cost no more than all that.
        ended = Way(way.function, self, way.memory.copy(self), way.steps, list(way.calls))
        self.ends.append((ended, list(self.where)))
        given = way.calls[-1][1]
        returned = way.memory.new(function.returns)
        way.spoil(frame)

        def after() -> Most:
            return returned_sizes(way.memory, function, returned, frame)

        self.where += self._facts(function, given, after)
        return returned


AFTER = "after "
# Which variant is returned, as a number.
VARIANT = "_0.#"


def returned_sizes(memory: Memory, function: Function, returned: Any, frame: Frame | None) -> Most:
    """The sizes of what a function returned, and those of what it could write to."""
    found = {
        f"_0.{it}" if it else "_0": size
        for it, size in memory.sizes(function.returns, returned).items()
    }
    plain = behind(function.returns)
    if plain.name in ("Option", "bool") and isinstance(returned, Made):
        found[VARIANT] = memory.variant(plain, returned)
    written = frame.memory if frame else memory
    cells = [it for it in written.values if it.startswith("*_")]
    inner = Memory(
        memory.program, memory.world, written.types, {it: written.values[it] for it in cells}
    )
    return found | {AFTER + it: size for it, size in sizes(inner).items()}


@dataclass
class Piece:
    """A way through a piece, and what holds where it is taken."""

    way: Way
    where: list[Any]


@dataclass
class Start:
    """Any state at a cut, and what holds of it."""

    at: str
    memory: Memory
    where: list[Any]


def entry(program: Program, function: Function) -> Start:
    """Any state in which the function is called."""
    world = Unknowns(START, [], [], _no_facts)
    memory = Memory(program, world, dict(function.types), stands=function.stands)
    for local in function.args:
        memory.values[local] = memory.any(function.types[local], local)
    sizes(memory)
    return Start(START, memory, world.where)


def head(at: str, arrived: Memory) -> Start:
    """Any state at a head that is like one which got there."""
    world = Unknowns(at, [], [], _no_facts)
    memory = renewed(arrived, world, at)
    sizes(memory)
    return Start(at, memory, world.where)


def _no_facts(*_: Any) -> list[Any]:
    raise Unsupported("a call before the start")


def pieces(function: Function, start: Start, facts: Facts) -> Iterator[Piece]:
    """Every way on from there."""
    left: list[list[bool]] = [[]]
    ends: dict[str, Piece] = {}
    count = 0
    while left:
        count += 1
        if count > MOST_WAYS:
            raise Unsupported("too many ways through one piece")
        world = Unknowns(f"{start.at}'", list(start.where), left.pop(), facts)
        way = Way(function, world, start.memory.copy(world))
        try:
            way.go(start.at)
            # One that panics at once costs nothing, but for the entry.
            costs = way.calls or not _is_0(way.steps)
            if way.to or way.returns or costs or start.at == START:
                yield Piece(way, world.where)
        except Dead:
            pass
        left += world.others
        for ended, where in world.ends:
            ends.setdefault(repr((where, ended.calls)), Piece(ended, where))
    yield from ends.values()


def _is_0(steps: Number) -> bool:
    return isinstance(steps, int) and steps == 0
