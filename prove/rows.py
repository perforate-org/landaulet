"""What the formulas are asked to keep in one state, as rows for a linear program."""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from fractions import Fraction
from trace import Step
from typing import Any

from invariants import Relation
from linear import Row
from mir import START, Function
from terms import Family, Formula, Term, total

# A formula for the entry and for each head.
Formulas = dict[str, Formula]


@dataclass
class Proved:
    """What a function is known to take at most, and to return."""

    bound: Formula
    base: Fraction | None
    returns: list[Relation]


class Rows:
    """Makes the rows for formulas of one family, each coefficient named by its head and term."""

    def __init__(
        self,
        function: Function,
        family: Family,
        terms: dict[str, list[Term]],
        proved: dict[str, Proved],
    ) -> None:
        self.function, self.family, self.terms, self.proved = function, family, terms, proved

    def is_too_large(self, *states: Mapping[str, int] | None) -> bool:
        """Whether a power of such a size has no room anywhere."""
        return self.family.base is not None and any(
            size > 400 for state in states for size in (state or {}).values()
        )

    def above(self, at: str, sizes: Mapping[str, int], least: int) -> Row | None:
        """That the formula there is no less than this. None if that is too large to ask."""
        if self.is_too_large(sizes):
            return None
        return Row.of(self._at(at, sizes), Fraction(least))

    def of(self, step: Step) -> Row | None:
        """That a piece keeps its inequality."""
        if self.is_too_large(step.sizes, step.after, *(given for _, given in step.calls)):
            return None
        by = self._at(step.at, step.sizes)
        for more in self._taken(step):
            for name, value in more.items():
                by[name] = by.get(name, Fraction(0)) - value
        known = [(self.proved[it], given) for it, given in step.calls if it != self.function.name]
        calls = sum((total(it.bound, given, it.base) for it, given in known), Fraction(0))
        return Row.of(by, calls + step.steps + (step.at == START))

    def _taken(self, step: Step) -> list[dict[Any, Fraction]]:
        """The formulas that have to fit into the one at the start."""
        name = self.function.name
        taken = [self._at(START, given) for it, given in step.calls if it == name]
        return [*taken, self._at(step.to, step.after or {})] if step.to else taken

    def _at(self, at: str, sizes: Mapping[str, int]) -> dict[Any, Fraction]:
        return {(at, term): term.at(sizes, self.family.base) for term in self.terms[at]}
