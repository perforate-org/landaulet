"""Looks for formulas of one family that prove a bound."""

from __future__ import annotations

import random
from collections.abc import Callable
from dataclasses import dataclass
from enum import Enum
from trace import Trace
from typing import Any

from cuts import Cut
from inequality import Inequality, Unsure, falls_after
from linear import Impossible, Program, Row, Unround
from mir import START, Function
from rows import Formulas, Proved, Rows
from terms import Family, Term

# How many rows from runs are kept, and how many of them are used at once.
MOST_ROWS, FIRST_ROWS = 4000, 40


class End(Enum):
    """How a search for a bound in one family of formulas ended."""

    PROVED = "proved"
    NONE = "there is none"
    # A thorough search may find more.
    UNROUND = "no round coefficients"
    UNSURE = "z3 cannot tell"
    LATE = "out of time"
    POWER = "it calls a function that takes a power of something else"


@dataclass
class Known:
    """What is known of a function, whatever family of formulas is tried."""

    function: Function
    cuts: dict[str, Cut]
    proved: dict[str, Proved]
    traces: list[Trace]


class Attempt:
    """One family of formulas, and the states learned from so far."""

    def __init__(
        self,
        known: Known,
        family: Family,
        allowed: Callable[[Term], bool],
    ) -> None:
        self._cuts = known.cuts
        terms = {
            at: [
                term
                for term in family.terms(cut.names, within=at != START)
                if at != START or allowed(term)
            ]
            for at, cut in self._cuts.items()
        }
        self._rows = Rows(known.function, family, terms, known.proved)
        names = [(at, term) for at, each in terms.items() for term in each]
        self._program = Program(names, powers=family.base is not None)
        self._cost: dict[Any, float] = dict.fromkeys(names, 0.0)
        self._learn_from(known.traces)

    def _learn_from(self, traces: list[Trace]) -> None:
        rows = []
        for trace in traces:
            rows += map(self._rows.of, trace.pieces)
            # A whole run rules out at once what grows too slowly.
            self._learn(self._rows.above(START, trace.sizes, trace.steps), used=True)
            self._weigh(trace)
        first = set(random.Random(0).sample(range(len(rows)), min(FIRST_ROWS, len(rows))))
        for at, row in enumerate(rows[:MOST_ROWS]):
            self._learn(row, used=at in first)
        for size in (10, 20) if self._rows.family.base else (64, 1024):
            sizes = dict.fromkeys(self._cuts[START].names, size)
            self._learn(self._rows.above(START, sizes, 0), used=True)

    def _weigh(self, trace: Trace) -> None:
        """A bound is the better the closer it comes to what the runs took that were followed."""
        if not trace.pieces or self._rows.is_too_large(trace.sizes):
            return
        for term in self._rows.terms[START]:
            value = float(term.at(trace.sizes, self._rows.family.base))
            self._cost[START, term] += value / (1 + trace.steps)

    def _is_too_large(self, *states: dict[str, int] | None) -> bool:
        """Whether a power of such a size has no room anywhere."""
        return self._rows.family.base is not None and any(
            size > 400 for state in states for size in (state or {}).values()
        )

    def _learn(self, row: Row | None, *, used: bool) -> bool:
        return row is not None and self._program.learn(row, used=used)

    def go_on(self, *, thorough: bool) -> End | None:
        """Tries the formulas that fit best all that is known, and learns from what breaks them. Tells
        how the search ended, once it did."""
        try:
            self.formulas = self._guess(thorough=thorough)
        except Impossible:
            return End.NONE
        except Unround:
            return End.UNROUND
        new, unsure = self._check()
        if new:
            return None
        return End.UNSURE if unsure else End.PROVED

    def _guess(self, *, thorough: bool) -> Formulas:
        try:
            found = self._program.solve(self._cost)
        except Unround as error:
            if not thorough:
                raise
            # What breaks these teaches what the right ones are, and they are proved like any other.
            found = error.rough
        terms = self._rows.terms
        return {at: {term: found[at, term] for term in each} for at, each in terms.items()}

    def _check(self) -> tuple[int, int]:
        """Asks z3 about every inequality. Tells how many states it learned from, and how many
        inequalities z3 could not settle."""
        new = unsure = 0
        for cut in self._cuts.values():
            asked = [Inequality(self._rows, self.formulas, cut, piece) for piece in cut.pieces]
            for answer in [*(it.broken() for it in asked), self._below_0(cut)]:
                if isinstance(answer, Row) and self._learn(answer, used=True):
                    new += 1
                elif answer is not None:
                    unsure += 1
        return new, unsure

    def _below_0(self, cut: Cut) -> Row | Unsure | None:
        """Where the formula of a head can be below 0."""
        if cut.at != START:
            falls = self._falls(cut.at)
            if falls is None or isinstance(falls, Row) and falls not in self._program:
                return falls
        return Inequality(self._rows, self.formulas, cut, None).broken()

    def _falls(self, to: str) -> Row | Unsure | None:
        """Where it falls below 0 though no formula was before. If nowhere, it never does."""
        leading = [(cut, it) for cut in self._cuts.values() for it in cut.pieces if it.way.to == to]
        answers = (falls_after(self._rows, self.formulas, *it) for it in leading)
        return next((it for it in answers if it is not None), None)
