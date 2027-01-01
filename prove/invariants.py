"""Finds what always holds of the sizes at the head of a loop.

Of some simple relations, those that every run showed are tried, and those are kept that z3 proves to
go on holding. What is left holds in every run, as it does at the start and is kept by each piece.
"""

from __future__ import annotations

import itertools
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from enum import Enum
from typing import Any

import z3

from mir import START
from unknowns import Piece

Sizes = Mapping[str, Any]


class Kind(Enum):
    LESS = "<"
    AT_MOST = "<="
    AT_MOST_1_OVER = "<= 1 +"
    AT_MOST_2_OVER = "<= 2 +"
    SOME = ">= 1"
    TWO = ">= 2"
    TOGETHER = "+"


HOLDS: dict[Kind, Callable[..., Any]] = {
    Kind.LESS: lambda a, b: a < b,
    Kind.AT_MOST: lambda a, b: a <= b,
    Kind.AT_MOST_1_OVER: lambda a, b: a <= b + 1,
    Kind.AT_MOST_2_OVER: lambda a, b: a <= b + 2,
    Kind.SOME: lambda a: a >= 1,
    Kind.TWO: lambda a: a >= 2,
    Kind.TOGETHER: lambda a, b, c: a + b <= c,
}

# Each is said by any that stands before it.
CHAINS = (
    (Kind.LESS, Kind.AT_MOST, Kind.AT_MOST_1_OVER, Kind.AT_MOST_2_OVER),
    (Kind.TWO, Kind.SOME),
)

# More sizes than this make too many sums of two of them.
MOST_SUMMED = 6


@dataclass(frozen=True)
class Relation:
    kind: Kind
    names: tuple[str, ...]

    def holds(self, sizes: Sizes) -> Any:
        return HOLDS[self.kind](*(sizes[it] for it in self.names))

    def is_about(self, names: Iterable[str]) -> bool:
        return set(self.names) <= set(names)


def _candidates(names: list[str], given: list[str]) -> Iterable[Relation]:
    every = names + given
    for kind, count in [(Kind.SOME, 1), (Kind.TWO, 1), *((it, 2) for it in CHAINS[0])]:
        yield from (Relation(kind, it) for it in itertools.permutations(every, count))
    if len(names) <= MOST_SUMMED:
        for a, b in itertools.combinations(names, 2):
            yield from (Relation(Kind.TOGETHER, (a, b, c)) for c in names if c not in (a, b))


def solver(*facts: Any, seconds: float = 1) -> z3.Solver:
    made = z3.Solver()
    made.set("timeout", int(seconds * 1000))
    made.add(*facts)
    return made


@dataclass
class Move:
    """A piece that goes from one head to another, with the sizes at both."""

    piece: Piece
    start: str
    here: Sizes
    after: Sizes


def find(
    moves: list[Move],
    seen: Mapping[str, list[Sizes]],
    names: Mapping[str, list[str]],
    given: list[str],
) -> dict[str, list[Relation]]:
    """What holds at each head. ``seen`` are the sizes that the runs had there, ``given`` the names of
    those that the function was called with."""
    found: dict[str, list[Relation]] = {START: []}
    for at, states in seen.items():
        each = _candidates(names[at], given) if states else []
        found[at] = [it for it in each if all(it.holds(sizes) for sizes in states)]
    changed = True
    while changed:
        changed = False
        for move in moves:
            to = move.piece.way.to
            kept = _kept(move, found[move.start], found[to])
            changed |= len(kept) < len(found[to])
            found[to] = kept
    return found


def _kept(move: Move, known: list[Relation], asked: list[Relation]) -> list[Relation]:
    """Those that still hold after the piece."""
    holding = [it.holds(move.here) for it in known]
    asking = solver(*move.piece.where, *holding)
    while asked:
        asking.push()
        asking.add(z3.Or(*(z3.Not(it.holds(move.after)) for it in asked)))
        answer = asking.check()
        state = asking.model() if answer == z3.sat else None
        asking.pop()
        if answer == z3.unsat:
            return asked
        if state is None:
            return [it for it in asked if asking.check(z3.Not(it.holds(move.after))) == z3.unsat]
        # One state rules out all that it breaks.
        left = [it for it in asked if _is_true(state, it.holds(move.after))]
        if len(left) == len(asked):
            return []
        asked = left
    return asked


def _is_true(state: z3.ModelRef, fact: Any) -> bool:
    return z3.is_true(state.eval(z3.And(fact), model_completion=True))


def shortened(relations: list[Relation], names: list[str]) -> list[Relation]:
    """Those about these sizes, without the ones that another says already."""
    known = set(relations)

    def is_said(it: Relation) -> bool:
        chain = next((chain for chain in CHAINS if it.kind in chain), ())
        stronger = itertools.takewhile(lambda kind: kind is not it.kind, chain)
        return any(Relation(kind, it.names) in known for kind in stronger)

    return [it for it in relations if it.is_about(names) and not is_said(it)]


def independent(relations: list[Relation], names: list[str]) -> list[str]:
    """The sizes without those that are another, or 1 more than another."""
    known = set(relations)

    def tied(a: str, b: str) -> bool:
        same = {Relation(Kind.AT_MOST, (a, b)), Relation(Kind.AT_MOST, (b, a))}
        following = {Relation(Kind.LESS, (a, b)), Relation(Kind.AT_MOST_1_OVER, (b, a))}
        return same <= known or following <= known

    kept: list[str] = []
    for name in names:
        if not any(tied(name, it) or tied(it, name) for it in kept):
            kept.append(name)
    return kept
