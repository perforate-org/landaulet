"""What falls when a loop turns, and so tells how often it does."""

from __future__ import annotations

import itertools
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from enum import Enum
from typing import Any

import z3

from cuts import Cut
from function import START
from invariants import solver
from reading import MOST_FIXED, Indirect, Reading
from unknowns import Piece


class Turning(Enum):
    """Whether a piece goes on to the next turn of a loop, or out of it."""

    ON = "on"
    OUT = "out"


@dataclass
class Jump:
    """A piece that leads to the head of a loop, and what it makes of the sizes there."""

    at: str
    to: str
    piece: Piece
    reading: Reading
    after: dict[str, Any]


@dataclass(frozen=True)
class Fall:
    """How far a size or a number is above another size, or above 0, that falls when a loop turns."""

    size: str | int
    above: str | None
    over: int

    def most(self, sizes: dict[str, Any]) -> Any:
        return self.size if isinstance(self.size, int) else sizes[self.size]

    def at(self, sizes: dict[str, Any]) -> Any:
        return self.most(sizes) - (sizes[self.above] if self.above else 0) + self.over

    def is_at(self, sizes: dict[str, Any]) -> bool:
        return all(it in sizes for it in (self.size, self.above) if isinstance(it, str))


def groups(
    nodes: Iterable[Any], leads: Callable[[Any], Iterable[Any]]
) -> dict[Any, frozenset[Any]]:
    """Of each, those that it leads to and that lead back to it. One alone is in a group by itself."""
    nodes = list(nodes)
    reached: dict[Any, set[Any]] = {}
    for node in nodes:
        found, left = set(), [node]
        while left:
            new = set(leads(left.pop())) - found
            found |= new
            left += new
        reached[node] = found
    return {it: frozenset({it, *(o for o in reached[it] if it in reached[o])}) for it in nodes}


def numbers_in(cut: Cut) -> list[int]:
    """The numbers that something is compared with on the way from there."""
    found, left = set(), [it for piece in cut.pieces for it in piece.where]
    while left:
        it = left.pop()
        if z3.is_int_value(it) and 0 < it.as_long() <= MOST_FIXED:
            found.add(it.as_long())
        left += it.children()
    return sorted(found)


class Loops:
    """The loops that the heads are in, and what falls in each.

    The head of a loop that has something which falls with each turn stands for it. Those left over are
    in the loops within it.
    """

    def __init__(self, cuts: dict[str, Cut], jumps: list[Jump]) -> None:
        self._cuts, self._jumps = cuts, jumps
        # Of each head, which others are in its loop, and what falls if that turns.
        self.of: dict[str, tuple[frozenset[str], Fall | None]] = {}
        try:
            self._find(frozenset(cuts) - {START})
        except Indirect:
            # What does not depend on how often that loop turns can still be told.
            self.of = {}

    def _find(self, heads: frozenset[str]) -> None:
        """Finds what falls in each loop, and then in those within it."""

        def leads(at: str) -> Iterator[str]:
            return (it.to for it in self._jumps if it.at == at and it.to in heads)

        for loop in set(groups(heads, leads).values()):
            inner = [it for it in self._jumps if it.at in loop and it.to in loop]
            if not inner:
                self.of |= {at: (loop, None) for at in loop}
                continue
            at, fall = self._falling(loop, inner)
            self.of[at] = loop, fall
            self._find(loop - {at})

    def _falling(self, loop: frozenset[str], inner: list[Jump]) -> tuple[str, Fall]:
        for at in sorted(loop):
            for fall in self._falls(at):
                if all(fall.is_at(self._cuts[it].here) for it in loop) and all(
                    self._is_falling(fall, it, turns=it.at == at) for it in inner
                ):
                    return at, fall
        raise Indirect

    def _falls(self, at: str) -> Iterator[Fall]:
        names = sorted(self._cuts[at].here, key=lambda it: not it.endswith("left"))
        numbers = numbers_in(self._cuts[at])
        for over in (0, 1):
            yield from (Fall(it, None, over) for it in names if not over)
            yield from (Fall(a, b, over) for a, b in itertools.permutations(names, 2))
            yield from (Fall(a, b, over) for a, b in itertools.product(numbers, names))

    def _is_falling(self, fall: Fall, move: Jump, *, turns: bool) -> bool:
        cut = self._cuts[move.at]
        if not fall.is_at(move.after):
            return False
        before, after = fall.at(cut.here), fall.at(move.after)
        if turns:
            broken = z3.Or(before < 1, after >= before)
        else:
            broken = z3.And(after > before, after > 0)
        return solver(*move.piece.where, *cut.facts(), broken, seconds=0.3).check() == z3.unsat

    def turning(self, at: str, to: str | None) -> Turning:
        loop, fall = self.of.get(at, (frozenset(), None))
        return Turning.ON if fall and to in loop else Turning.OUT
