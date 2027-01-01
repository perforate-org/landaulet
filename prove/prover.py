"""Proves that a function takes no more than so many steps, whatever it is given.

A step is the entry of a function or a turn of a loop. The proof is a formula for the entry and for
the head of each loop, in the sizes there, that is never below the steps still to come. That is so if
none is ever below 0 and each piece of code between two heads keeps

    formula here >= steps of the piece + what the functions called cost + formula at the next head

Runs on small inputs tell what the coefficients could be (``linear.py``), z3 looks for a state that
breaks an inequality, and what that state asks for is added, until there is no such state, or no such
coefficients. The formula at the entry is the bound.

What has to be right for a bound to hold: how ``mir.py``, ``walk.py`` and ``library.py`` read the
program, what ``terms.py`` tells of logarithms, roots and powers, and z3. The runs need not be.
"""

from __future__ import annotations

import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from trace import Trace
from typing import Any

import z3

import invariants
from attempt import Attempt, End, Known
from cuts import Cut, given_as
from invariants import Kind, Move, Relation, solver
from mir import START, Function
from rows import Proved
from terms import Family, Term
from unknowns import Piece, pieces
from values import Unsupported, all_sizes, sizes_at


@dataclass
class Found:
    """How a search for a bound in one family of formulas ended, and with what."""

    proved: Proved | None
    end: End


class Prover:
    """Knows the pieces of one function, and what holds between them."""

    def __init__(
        self,
        functions: dict[str, Function],
        name: str,
        proved: dict[str, Proved],
        traces: list[Trace],
    ) -> None:
        self._functions, self._function, self._proved = functions, functions[name], proved
        self._traces = traces
        args = self._function.args
        state, _, _ = pieces(functions, self._function, START, self._facts)
        self._given_names = list(given_as(all_sizes(args, [state[it] for it in args])))
        self._cuts = {at: self._cut(at) for at in self._function.cuts}
        self._relations = self._invariants()
        self._returns = list(self._returned())
        for at, cut in self._cuts.items():
            known = self._relations[at]
            cut.known = invariants.shortened(known, cut.names)
            cut.names = invariants.independent(known, cut.names)
        self._known = Known(self._function, self._cuts, proved, traces)

    def _cut(self, at: str) -> Cut:
        state, where, ways = pieces(self._functions, self._function, at, self._facts)
        here = sizes_at(self._function, at, state)
        # What the function was called with. It never changes, and ties to it what is returned.
        given = {it: z3.Int(f"{at} {it}") for it in self._given_names}
        if at == START:
            args = self._function.args
            given = given_as(all_sizes(args, [state[it] for it in args]))
        return Cut(at, here, where, given, list(ways), list(here), [])

    def _facts(self, name: str, args: list[Any], returned: Any) -> list[Any]:
        known = self._proved.get(name)
        if known is None and name != self._function.name:
            raise Unsupported(f"it calls `{name}`, for which there is no bound")
        sizes = given_as(all_sizes(self._functions[name].args, args)) | {"_0": returned}
        return [it.holds(sizes) for it in known.returns] if known else []

    def _invariants(self) -> dict[str, list[Relation]]:
        moves = [
            self._move(cut, it) for cut in self._cuts.values() for it in cut.pieces if it.way.to
        ]
        seen: dict[str, list[Any]] = {at: [] for at in self._function.heads}
        ran = ((trace.sizes, step) for trace in self._traces for step in trace.pieces)
        for sizes, step in ran:
            if step.to:
                seen[step.to].append(step.after | given_as(sizes))
        names = {at: cut.names for at, cut in self._cuts.items()}
        return invariants.find(moves, seen, names, list(self._cuts[START].given))

    def _move(self, cut: Cut, piece: Piece) -> Move:
        after = sizes_at(self._function, piece.way.to, piece.way.state) | cut.given
        return Move(piece, cut.at, cut.here | cut.given, after)

    def _returned(self) -> Iterator[Relation]:
        """What holds of the number returned."""
        if self._function.returns not in ("usize", "u64"):
            return
        for given in self._cuts[START].given:
            for kind in (Kind.LESS, Kind.AT_MOST):
                relation = Relation(kind, ("_0", given))
                if all(self._holds_after(relation, cut) for cut in self._cuts.values()):
                    yield relation

    def _holds_after(self, relation: Relation, cut: Cut) -> bool:
        known = [it.holds(cut.here | cut.given) for it in self._relations[cut.at]]
        ends = [it for it in cut.pieces if it.way.returns]
        return all(
            solver(
                *it.where, *known, z3.Not(relation.holds({"_0": it.way.state["_0"]} | cut.given))
            ).check()
            == z3.unsat
            for it in ends
        )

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
        return Found(Proved(bound, family.base, self._returns), end)
