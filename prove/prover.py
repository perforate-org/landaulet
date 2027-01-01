"""Proves that a function takes no more than so many steps, whatever it is given.

A step is the entry of a function, a turn of a loop, or what ``library/`` says that a call of the
standard library takes. The proof is a formula for the entry and for
the head of each loop, in the sizes there, that is never below the steps still to come. That is so if
none is ever below 0 and each piece of code between two heads keeps

    formula here >= steps of the piece + what the functions called cost + formula at the next head

Runs on small inputs tell what the coefficients could be (``linear.py``), z3 looks for a state that
breaks an inequality, and what that state asks for is added, until there is no such state, or no such
coefficients. The formula at the entry is the bound. Without a loop, or where no such formula is found,
``counted.py`` reads a bound off the code: how often a loop turns at most, times what a turn takes.

What has to be right for a bound to hold:

- how a program is read: ``names.py``, ``sources.py``, ``mir.py`` and ``instances.py``, and ``walk.py``
  with what it uses, ``memory.py``, ``places.py``, ``making.py``, ``arithmetic.py`` and ``frames.py``;
- what ``library/`` says of the standard library;
- what ``carried.py`` and ``iterators.py`` take for granted at the head of a loop;
- how ``reading.py``, ``loops.py``, ``changes.py`` and ``counted.py`` count;
- what ``lemmas.py`` tells of logarithms, roots and powers, and z3.

The runs need not be.
"""

from __future__ import annotations

import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from fractions import Fraction
from functools import cached_property
from trace import Trace
from typing import Any

import z3

import invariants
from attempt import Attempt, End, Known
from carried import ties
from counted import Counted
from cuts import Cut
from dependence import used
from frames import sizes
from function import START, Function
from invariants import Move, kept_by
from program import Program
from proved import Proved
from reading import Indirect
from relations import GIVEN, Kind, Relation, given_as
from terms import Family, Formula, Term
from unknowns import AFTER, VARIANT, Piece, Start, entry, head, pieces, returned_sizes
from values import Most, Needs, Unsupported

# More sizes than this make more formulas than can be looked through.
MOST_SIZES = 9


@dataclass
class Found:
    """How a search for a bound in one family of formulas ended, and with what."""

    proved: Proved | None
    end: End


class Prover:
    """Knows the pieces of one function, and what holds between them."""

    def __init__(self, program: Program, name: str, runs: Callable[[], list[Trace]]) -> None:
        self._program, self._function = program, program.functions[name]
        self._runs = runs
        start = entry(program, self._function)
        self._given = sizes(start.memory)
        self._cuts = dict(self._reached(start))
        for cut in self._cuts.values():
            cut.names = self._telling(cut)
        self._relations = self._invariants()
        self._returns = self._returned()
        for at, cut in self._cuts.items():
            known = self._relations[at]
            cut.known = invariants.shortened(known, cut.names)
            cut.names = invariants.independent(known, cut.names)[:MOST_SIZES]

    @cached_property
    def traces(self) -> list[Trace]:
        """Some runs, which take long, and are of use only where there is something to look for."""
        return self._runs()

    @cached_property
    def _known(self) -> Known:
        return Known(self._function, self._cuts, self._program.proved, self.traces)

    def _reached(self, start: Start) -> Iterator[tuple[str, Cut]]:
        """The cuts that something gets to, each with any state that is like one which does."""
        left, tied = [start], {START: {}}
        while left:
            cut = self._cut(left.pop())
            yield cut.at, cut
            for way in [it.way for it in cut.pieces if it.way.to]:
                if way.to not in tied:
                    tied[way.to] = ties(way.memory)
                    left.append(head(way.to, way.memory))
                elif tied[way.to] != ties(way.memory):
                    raise Unsupported("a borrow that is another one from turn to turn")

    def _cut(self, start: Start) -> Cut:
        kept = None
        if start.at != START:
            needed = self._function.needed(start.at)
            kept = [it for it in needed if it in self._function.telling]
        here = sizes(start.memory, kept)
        # What the function was called with. It never changes, and ties to it what is returned.
        given = {it: z3.Int(f"{start.at} {it}") for it in given_as(self._given)}
        if start.at == START:
            given = given_as(self._given)
        ways = list(pieces(self._function, start, self._facts))
        return Cut(start.at, here, start.where, given, ways, list(here), [])

    def _telling(self, cut: Cut) -> list[str]:
        """The sizes there that something depends on."""
        return [it for it in cut.names if it in self._used()[cut.at]]

    def _used(self) -> dict[str, set[str]]:
        if not hasattr(self, "_uses"):
            self._uses = used(self._cuts)
        return self._uses

    def _facts(self, function: Function, given: Most, after: Callable[[], Most]) -> list[Any]:
        known = self._program.proved.get(function.name)
        if function is self._function:
            return []
        if known is None:
            raise Needs(function.name)
        if not known.returns and not known.sizes:
            return []
        made = after()
        there = given_as(given) | made
        found = [it.holds(there) for it in known.returns if set(it.names) <= set(there)]
        most = {name: known.most(name, given) for name in known.sizes if name in made}
        return found + [made[name] <= it for name, it in most.items() if it is not None]

    def _invariants(self) -> dict[str, list[Relation]]:
        moves = [
            self._move(cut, it) for cut in self._cuts.values() for it in cut.pieces if it.way.to
        ]
        seen: dict[str, list[Any]] = {at: [] for at in self._cuts if at != START}
        runs = self.traces if seen else []
        ran = ((trace.sizes, step) for trace in runs for step in trace.pieces)
        for given, step in ran:
            if step.to in seen:
                seen[step.to].append(step.after | given_as(given))
        names = {at: cut.names for at, cut in self._cuts.items()}
        given_ = [it for it in self._cuts[START].given if it[len(GIVEN) :] in self._used()[START]]
        return invariants.find(moves, seen, names, given_)

    def _move(self, cut: Cut, piece: Piece) -> Move:
        return Move(piece, cut.at, cut.here | cut.given, piece.way.after() | cut.given)

    def _returned(self) -> list[Relation]:
        """What holds of what is returned, and of what was written to."""
        ends = [(cut, it) for cut in self._cuts.values() for it in cut.pieces if it.way.returns]
        found: list[Relation] | None = None
        for cut, piece in ends:
            made = self._at_end(piece)
            if found is None:
                found = list(_guesses(made, cut.given))
            known = [it.holds(cut.here | cut.given) for it in self._relations[cut.at]]
            there = made | cut.given
            asked = [it for it in found if set(it.names) <= set(there)]
            found = kept_by([*piece.where, *known], there, asked)
        return found or []

    def _sizes(self) -> dict[str, Formula]:
        """What the sizes of what is returned are at most, where no relation says so."""
        told = {it.names[0] for it in self._returns if it.kind in (Kind.LESS, Kind.AT_MOST)}
        ends = [(at, it) for at, cut in self._cuts.items() for it in cut.pieces if it.way.returns]
        made = [(at, piece, self._at_end(piece)) for at, piece in ends]
        found = {}
        for name in {name for *_, it in made for name in it} - told - {VARIANT}:
            each = [(at, piece, it.get(name)) for at, piece, it in made]
            try:
                found[name] = self._counted.most(each)
            except Indirect:
                continue
        return found

    def _at_end(self, piece: Piece) -> Most:
        memory = piece.way.memory
        returned = memory.values.get("_0", ())
        return returned_sizes(memory, self._function, returned, None)

    @property
    def has_loops(self) -> bool:
        return len(self._cuts) > 1

    @cached_property
    def _counted(self) -> Counted:
        return Counted(self._cuts, self._program.proved)

    def _proved(self, bound: Formula, base: Fraction | None) -> Proved:
        return Proved(bound, base, self._returns, self._sizes())

    def counted(self) -> Proved | None:
        """The bound that the code shows by itself, if sizes tell how often each loop turns."""
        try:
            return self._proved(self._counted.bound(), None)
        except Indirect:
            return None

    def search(
        self, family: Family, allowed: Callable[[Term], bool], until: float, *, thorough: bool
    ) -> Found:
        """Looks for a bound in this family, made of the terms allowed.

        A thorough search goes on where no round coefficients are found. That takes long, and does so
        too in a family that has no bound.
        """
        if any(it.base not in (None, family.base) for it in self._known.proved.values()):
            return Found(None, End.POWER)
        attempt = Attempt(self._known, family, allowed)
        end = None
        while end is None:
            end = attempt.go_on(thorough=thorough) if time.monotonic() < until else End.LATE
        if end is not End.PROVED:
            return Found(None, end)
        bound = {term: by for term, by in attempt.formulas[START].items() if by}
        return Found(self._proved(bound, family.base), end)


# More pairs of what is returned and what is given take too long to ask about.
MOST_GUESSES = 300


def _guesses(made: Most, given: Most) -> Iterator[Relation]:
    for name in made if VARIANT in made else ():
        if name.startswith(AFTER) and GIVEN + name.removeprefix(AFTER) in given:
            given_ = GIVEN + name.removeprefix(AFTER)
            yield Relation(Kind.TOGETHER, (VARIANT, name, given_))
    pairs = [(a, b) for a in made if a != VARIANT for b in given][:MOST_GUESSES]
    for kind in (Kind.LESS, Kind.AT_MOST, Kind.AT_MOST_1_OVER):
        # That it is no more than 1 over is of use for what grows.
        yield from (
            Relation(kind, it)
            for it in pairs
            if kind is not Kind.AT_MOST_1_OVER or it[0].startswith(AFTER)
        )
