"""Asks z3 whether formulas keep what they have to in every state, and for a state where they do not."""

from __future__ import annotations

import math
from trace import Step
from typing import Any

import z3

from cuts import Cut
from function import START
from invariants import solver
from lemmas import Lemmas
from linear import Row
from rows import Formulas, Rows
from unknowns import Piece

# What the sizes of a state to learn from are kept under first: small ones are found soonest.
SMALL = 6


class Unsure:
    """Neither proved nor broken."""


UNSURE = Unsure()


class Inequality:
    """That a piece keeps its inequality, or, without a piece, that a formula is not below 0."""

    def __init__(self, rows: Rows, formulas: Formulas, cut: Cut, piece: Piece | None) -> None:
        self._rows, self._cut, self._piece = rows, cut, piece
        self._lemmas = Lemmas(rows.family.base, cut.here.values())
        self._calls = self._called()
        self._after = None
        if piece and piece.way.to:
            self._after = self._plain(piece.way.after())
        if piece:
            self._steps = self._lemmas.known(piece.way.steps)
        scale = math.lcm(_scale(formulas), *(_scale({"": it.bound}) for it in rows.proved.values()))
        here = self._lemmas.total(formulas[cut.at], cut.here, scale)
        where = piece.where if piece else cut.where
        self._facts = [*map(self._lemmas.known, where), *cut.facts()]
        self._breaks = here < self._needed(formulas, scale)

    def _called(self) -> list[tuple[str, dict[str, Any]]]:
        calls = self._piece.way.calls if self._piece else []
        return [(name, self._plain(given)) for name, given in calls]

    def _plain(self, sizes: dict[str, Any]) -> dict[str, Any]:
        return {name: self._lemmas.known(size) for name, size in sizes.items()}

    def _needed(self, formulas: Formulas, scale: int) -> Any:
        if not self._piece:
            return z3.IntVal(0)
        needed = z3.IntVal(0) + scale * (self._steps + int(self._cut.at == START))
        for name, given in self._calls:
            known = self._rows.proved.get(name)
            bound = known.bound if known else formulas[START]
            needed = needed + self._lemmas.total(bound, given, scale)
        if self._after is not None:
            needed = needed + self._lemmas.total(formulas[self._piece.way.to], self._after, scale)
        return needed

    def broken(self) -> Row | Unsure | None:
        """What to learn from a state that breaks it, or ``None`` if z3 proves that there is none."""
        # Most that can be broken are so by a small state, which is found sooner than no proof.
        if (row := self._state(SMALL, 2.5)) is not None:
            return row
        if self._is_proved():
            return None
        for top, seconds in ((40, 2.5), (None, 4)):
            if (row := self._state(top, seconds)) is not None:
                return row
        return UNSURE

    def _state(self, top: int | None, seconds: float) -> Row | Unsure | None:
        """What to learn from a state that breaks it, with sizes up to ``top``, if one is found."""
        small = [] if top is None else [it <= top for it in self._cut.here.values()]
        # With tables for logarithms what z3 finds is a state, and no mistake about logarithms.
        asking = solver(
            *self._facts, self._breaks, *small, *self._lemmas.table(top), seconds=seconds
        )
        if asking.check() != z3.sat:
            return None
        return self._row(asking.model()) or UNSURE

    def _is_proved(self) -> bool:
        facts = [*self._facts, self._breaks, *self._lemmas.facts()]
        if solver(*facts, seconds=2.5).check() == z3.unsat:
            return True
        products = self._cut.products() if self._rows.family.degree >= 2 else []
        return bool(products) and solver(*facts, *products, seconds=4).check() == z3.unsat

    def _row(self, state: z3.ModelRef) -> Row | None:
        here = _numbers(state, self._cut.here)
        if not self._piece:
            return self._rows.above(self._cut.at, here, 0)
        calls = [(name, _numbers(state, given)) for name, given in self._calls]
        after = _numbers(state, self._after) if self._after is not None else None
        way = self._piece.way
        steps = _numbers(state, {"": self._steps})[""]
        return self._rows.of(Step(self._cut.at, here, steps, calls, way.to, after))


def _scale(formulas: Formulas) -> int:
    """What makes all coefficients whole."""
    return math.lcm(*(by.denominator for it in formulas.values() for by in it.values()))


def _smallest(asking: z3.Solver, sizes: list[Any]) -> z3.ModelRef:
    """A state that the solver finds, with small sizes if there is one."""
    found = asking.model()
    small = asking.check(*(it <= SMALL for it in sizes)) == z3.sat
    return asking.model() if small else found


def _numbers(state: z3.ModelRef, sizes: dict[str, Any]) -> dict[str, int]:
    def number(size: Any) -> int:
        if isinstance(size, int):
            return size
        return state.eval(size, model_completion=True).as_long()

    return {name: number(size) for name, size in sizes.items()}


def falls_after(rows: Rows, formulas: Formulas, cut: Cut, piece: Piece) -> Row | Unsure | None:
    """Where the formula at the next head is below 0 though the one here was not."""
    to = piece.way.to
    lemmas = Lemmas(rows.family.base, cut.here.values())
    after = {name: lemmas.known(size) for name, size in piece.way.after().items()}
    scale = _scale(formulas)
    before = lemmas.total(formulas[cut.at], cut.here, scale)
    now = lemmas.total(formulas[to], after, scale)
    facts = [*map(lemmas.known, piece.where), *cut.facts(), *lemmas.facts()]
    asking = solver(*facts, before >= 0, now < 0, seconds=1.5)
    answer = asking.check()
    if answer == z3.unsat:
        return None
    if answer != z3.sat:
        return UNSURE
    state = _smallest(asking, list(cut.here.values()))
    return rows.above(to, _numbers(state, after), 0) or UNSURE
