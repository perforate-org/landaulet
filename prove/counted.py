"""Reads a bound off the code, where sizes tell how often each loop turns at most.

A loop turns no more often than a size that falls with each turn allows. What changes from turn to turn
is no more than it was before the loop and what the turns add to it. So each size at the head of a loop
is no more than a formula in the sizes that the function is given, and so is what a turn takes.

The bound is coarser than one that a search finds: it takes all turns to be as long as the longest.
"""

from __future__ import annotations

from collections.abc import Iterator
from fractions import Fraction
from typing import Any

from changes import Changes, Node
from cuts import Cut
from formulas import ONE, added, function_of, largest, product
from function import START
from loops import Jump, Loops, Turning
from proved import Proved
from reading import Indirect, Reading
from terms import Formula, Term
from unknowns import Piece

# Longer formulas than this take too long to work with.
MOST_TERMS = 400


class Counted:
    """What the sizes at the heads of loops are at most, and how often each is got to."""

    def __init__(self, cuts: dict[str, Cut], proved: dict[str, Proved]) -> None:
        self._cuts, self._proved = cuts, proved
        self._moves = [
            Jump(at, it.way.to, it, Reading(it, cut.here), it.way.after())
            for at, cut in cuts.items()
            for it in cut.pieces
            if it.way.to
        ]
        self._caps: dict[Node, Formula | None] = {}
        self._taken: dict[tuple[str, Turning], Formula | None] = {}
        self._loops = Loops(cuts, self._moves)
        self._changes = Changes(cuts, self._moves)

    def most(self, values: list[tuple[str, Piece, Any]]) -> Formula:
        """What a size is at most that each of these pieces ends with."""
        if any(it is None for *_, it in values):
            raise Indirect
        return largest(
            self._lifted(at, Reading(piece, self._cuts[at].here).most(value))
            for at, piece, value in values
        )

    def bound(self) -> Formula:
        found: dict[tuple[str, Turning], list[Formula]] = {}
        for at, cut in self._cuts.items():
            for it in cut.pieces:
                steps = Reading(it, cut.here).steps(self._proved, _owed(cut, it))
                found.setdefault((at, self._loops.turning(at, it.way.to)), []).append(steps)
        bound = added([ONE, *self._each_time(found)])
        if len(bound) > MOST_TERMS:
            raise Indirect
        return bound

    def _each_time(self, found: dict[tuple[str, Turning], list[Formula]]) -> Iterator[Formula]:
        """The largest of each of these, as often as there is one."""
        for (at, turn), each in found.items():
            if most := largest(each):
                yield product(self._times(at, turn), self._lifted(at, most))

    def _times(self, at: str, turn: Turning) -> Formula:
        """How often pieces from a cut are taken at most that go on in its loop, or that leave it."""
        if (at, turn) not in self._taken:
            self._taken[at, turn] = None
            self._taken[at, turn] = self._counted(at, turn)
        found = self._taken[at, turn]
        if found is None:
            raise Indirect
        return found

    def _counted(self, at: str, turn: Turning) -> Formula:
        if at == START:
            return ONE
        if at not in self._loops.of:
            raise Indirect
        loop, fall = self._loops.of[at]
        entering = [it for it in self._moves if it.to in loop and it.at not in loop]
        ways = {(it.at, self._loops.turning(it.at, it.to)) for it in entering}
        entered = added(self._times(*it) for it in sorted(ways, key=str))
        if turn is Turning.OUT or fall is None:
            return entered
        most = largest(self._lifted(it.at, it.reading.most(fall.most(it.after))) for it in entering)
        return product(entered, added([most, {Term(): Fraction(fall.over)}]))

    def _lifted(self, at: str, formula: Formula) -> Formula:
        """A formula in the sizes at a cut as one in those that the function is given."""
        if at == START:
            return formula
        parts = []
        for term, by in formula.items():
            part: Formula = {Term(): by}
            for size in term.sizes:
                part = product(part, self._cap(at, size))
            if term.of:
                part = product(part, function_of(term.of, self._cap(at, term.args[0])))
            parts.append(part)
        return added(parts)

    def _cap(self, at: str, size: str) -> Formula:
        """What a size at the head of a loop never is above."""
        node = at, size
        if node not in self._caps:
            self._caps[node] = None
            self._caps[node] = self._highest(self._changes.tied(node))
        found = self._caps[node]
        if found is None:
            raise Indirect
        return found

    def _highest(self, group: frozenset[Node]) -> Formula:
        """What the sizes of a group start with, and all that the turns add."""
        starts: list[Formula] = []
        grows: dict[tuple[str, Turning], list[Formula]] = {}
        for to, at, formula in self._changes.leading(group):
            own = {size for from_, size in group if from_ == at}
            more = _without(formula, own)
            if more is None:
                starts.append(self._lifted(at, formula))
            elif more:
                grows.setdefault((at, self._loops.turning(at, to)), []).append(more)
        return added([largest(starts), *self._each_time(grows)])


def _owed(cut: Cut, piece: Piece) -> Any:
    """What the iterators still have to do after a piece, without what they had before.

    It is counted where they are made. Otherwise each turn would count all that an iterator does.
    """
    after = piece.way.after() if piece.way.to else {}
    before = cut.here if cut.at != START else {}
    return sum(_due(after)) - sum(_due(before))


def _due(sizes: dict[str, Any]) -> Iterator[Any]:
    return (size for name, size in sizes.items() if name.endswith(".due"))


def _without(formula: Formula, own: set[str]) -> Formula | None:
    """What a formula adds to one of these sizes, or ``None`` if it has none of them."""
    having = [it for it in formula if own & {*it.sizes, *it.args}]
    if not having:
        return None
    if len(having) > 1 or having[0].of or len(having[0].sizes) > 1 or formula[having[0]] > 1:
        raise Indirect
    return {term: by for term, by in formula.items() if term is not having[0]}
