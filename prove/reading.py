"""Reads what no value of a z3 term is above, as a formula in the sizes where a piece starts.

Sizes are never below 0, so what is taken away is left out, and a larger size makes a larger formula.
"""

from __future__ import annotations

from collections.abc import Iterator
from fractions import Fraction
from typing import Any

import z3

from formulas import ONE, added, function_of, largest, product
from lemmas import DIGITS
from proved import Proved
from terms import Formula, Of, Term
from unknowns import Piece


class Indirect(Exception):
    """It takes more than reading."""


# A size that is no more than this has no name in a bound.
MOST_FIXED = 1000


class Reading:
    """Reads what stands in one piece."""

    def __init__(self, piece: Piece, here: dict[str, Any]) -> None:
        self._piece = piece
        # What the unknowns are called that are sizes at the start.
        self._names = {
            size.decl().name(): name
            for name, size in here.items()
            if z3.is_expr(size) and z3.is_const(size) and z3.is_int(size)
        }
        self._most: dict[str, list[Any]] = {}
        for it in piece.where:
            if _is_bound(it):
                self._most.setdefault(it.arg(0).decl().name(), []).append(it.arg(1))
        self._open: set[str] = set()

    def steps(self, proved: dict[str, Proved], more: Any = 0) -> Formula:
        """What it takes, with what the functions that it calls do, and with ``more``."""
        total = [self.most(self._piece.way.steps + more)]
        for name, sizes in self._piece.way.calls:
            if name not in proved or proved[name].base is not None:
                raise Indirect
            total.append(self._called(proved[name], sizes))
        return added(total)

    def _called(self, known: Proved, sizes: dict[str, Any]) -> Formula:
        parts = []
        for term, by in known.bound.items():
            if by <= 0:
                continue
            part = {Term(): by}
            for name in term.sizes:
                part = product(part, self.most(sizes[name]))
            if term.of:
                # Two are how far the first is above the second, which is no more than the first.
                part = product(part, function_of(term.of, self.most(sizes[term.args[0]])))
            parts.append(part)
        return added(parts)

    def most(self, of: Any) -> Formula:
        return largest(self.either(of))

    def either(self, of: Any) -> list[Formula]:
        """Some formulas, one of which it is not above."""
        if isinstance(of, int):
            return [{Term(): Fraction(of)} if of > 0 else {}]
        return self._either(z3.simplify(of, som=True))

    def _either(self, of: Any) -> list[Formula]:
        if z3.is_int_value(of):
            return self.either(of.as_long())
        if z3.is_app_of(of, z3.Z3_OP_ITE):
            return [*self._either(of.arg(1)), *self._either(of.arg(2))]
        if z3.is_add(of):
            return [added(largest(self._either(it)) for it in of.children())]
        if z3.is_mul(of):
            return [self._product(of.children())]
        return self._unknown(of)

    def _product(self, factors: list[Any]) -> Formula:
        if any(z3.is_int_value(it) and it.as_long() < 0 for it in factors):
            return {}
        made = ONE
        for it in factors:
            if z3.is_app_of(it, z3.Z3_OP_ITE) and not self._is_size(it):
                raise Indirect
            made = product(made, largest(self._either(it)))
        return made

    def _is_size(self, of: Any) -> bool:
        """Whether it is never below 0, so that the product with another grows with it."""
        asking = z3.Solver()
        asking.set("timeout", 200)
        asking.add(*self._piece.where, of < 0)
        return asking.check() == z3.unsat

    def _unknown(self, of: Any) -> list[Formula]:
        if z3.is_app(of) and of.decl().eq(DIGITS):
            return [function_of(Of.BITS.value, self.most(of.arg(0)))]
        if not z3.is_const(of):
            raise Indirect
        called = of.decl().name()
        if called in self._names:
            return [{Term((self._names[called],)): Fraction(1)}]
        if called in self._open:
            raise Indirect
        self._open.add(called)
        try:
            found = list(self._bounds(called))
        finally:
            self._open.remove(called)
        if not found:
            raise Indirect
        # Any of them will do, and the shortest grows least.
        return min(found, key=lambda it: sum(sum(part.values()) for part in it))

    def _bounds(self, called: str) -> Iterator[list[Formula]]:
        for it in self._most.get(called, []):
            try:
                yield self.either(it)
            except Indirect:
                continue


def _is_bound(fact: Any) -> bool:
    is_one = z3.is_le(fact) or z3.is_lt(fact) or z3.is_eq(fact)
    if not is_one or not z3.is_int(fact.arg(0)) or not z3.is_const(fact.arg(0)):
        return False
    if z3.is_int_value(fact.arg(0)):
        return False
    # That a number fits its type says too little of it, unless that is a small one.
    return not z3.is_int_value(fact.arg(1)) or fact.arg(1).as_long() <= MOST_FIXED
