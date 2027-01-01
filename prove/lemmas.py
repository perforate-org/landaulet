"""What z3 is told of logarithms, roots and powers, of which it knows nothing."""

from __future__ import annotations

import itertools
from collections.abc import Iterable, Iterator, Mapping
from dataclasses import dataclass
from fractions import Fraction
from typing import Any

import z3

from terms import Formula, Of, Term, apart, exactly

# How many binary digits a number has, where it stands within other formulas.
DIGITS = z3.Function("digits", z3.IntSort(), z3.IntSort())


@dataclass
class _Known:
    of: Of
    x: Any
    value: Any
    # What it is multiplied by somewhere, which is never below 0.
    by: list[Any]


class Lemmas:
    """Makes numbers for z3 of functions that it does not know, and tells what it has to know."""

    def __init__(self, base: Fraction | None, sizes: Iterable[Any] = ()) -> None:
        self.base = base
        self._sizes = list(sizes)
        self._known: dict[tuple[Of, str], _Known] = {}

    def __bool__(self) -> bool:
        return bool(self._known)

    def term(self, term: Term, sizes: Mapping[str, Any]) -> Any:
        product = z3.IntVal(1)
        for name in term.sizes:
            product = product * sizes[name]
        if not term.of:
            return product
        known = self._function(Of(term.of), apart([sizes[it] for it in term.args]))
        if term.sizes:
            known.by.append(product)
        return product * known.value

    def total(self, formula: Formula, sizes: Mapping[str, Any], scale: int) -> Any:
        """``scale`` times the formula, which makes its coefficients whole."""
        each = [int(by * scale) * self.term(term, sizes) for term, by in formula.items() if by]
        return z3.Sum([z3.IntVal(0), *each])

    def _function(self, of: Of, x: Any) -> _Known:
        x = z3.simplify(z3.IntVal(x) if isinstance(x, int) else x)
        key = of, x.sexpr()
        if key not in self._known:
            name = f"{of.value}!{len(self._known)}"
            value = z3.Real(name) if of is Of.POWER else z3.Int(name)
            self._known[key] = _Known(of, x, value, [])
        return self._known[key]

    def known(self, formula: Any) -> Any:
        """The formula with a number that the lemmas are about for the digits of each size in it."""
        if isinstance(formula, int):
            return formula
        while (found := next(_digits(formula), None)) is not None:
            value = self._function(Of.BITS, found.arg(0)).value
            formula = z3.substitute(formula, (found, value))
        return formula

    def facts(self) -> list[Any]:
        """What holds of them, for all numbers."""
        known = list(self._known.values())
        out = [fact for it in known for fact in self._alone(it)]
        for a, b in itertools.permutations(known, 2):
            out += self._together(a, b)
        return out

    def _alone(self, it: _Known) -> list[Any]:
        x, value = it.x, it.value
        if it.of is Of.POWER:
            return [z3.Implies(x >= 0, value >= 1), z3.Implies(x == 0, value == 1)]
        if it.of is Of.ROOT:
            below = [z3.Implies(z3.And(y >= 0, y * y <= x), y <= value) for y in self._sizes]
            return [value >= 0, z3.Implies(x >= 0, _is_root(x, value)), *below]
        # How many numbers count as 0 and 1 is where the two logarithms differ.
        least = 1 if it.of is Of.BITS else 2
        return [
            value >= 0,
            value <= 64,
            z3.Implies(x < least, value == 0),
            z3.Implies(x >= least, value >= 1),
            z3.Implies(x >= least - 1, value <= x - least + 1),
        ]

    def _together(self, a: _Known, b: _Known) -> list[Any]:
        if (a.of, b.of) == (Of.CEILING, Of.BITS):
            return [
                z3.Implies(a.x <= b.x, a.value <= b.value),
                z3.Implies(b.x <= a.x, b.value <= a.value + 1),
                z3.Implies(b.x < a.x, b.value <= a.value),
            ]
        if a.of is not b.of:
            return []
        if a.of is Of.POWER:
            return [self._power(a, b, by) for by in (1, 2)]
        grows = [z3.Implies(a.x <= b.x, it * a.value <= it * b.value) for it in (1, *a.by)]
        if a.of is Of.ROOT:
            return grows
        halved = _is_half(a.of, a.x, b.x)
        return grows + [z3.Implies(halved, it * a.value + it <= it * b.value) for it in (1, *a.by)]

    def _power(self, a: _Known, b: _Known, more: int) -> Any:
        by = z3.RealVal(str(self.base**more))
        return z3.Implies(z3.And(a.x >= 0, b.x == a.x + more), b.value == by * a.value)

    def table(self, top: int | None) -> list[Any]:
        """What they are, up to ``top``, or for any number that fits. Slow to prove with, but every
        state that z3 finds with it can be."""
        return [fact for it in self._known.values() for fact in self._tabled(it, top)]

    def _tabled(self, it: _Known, top: int | None) -> list[Any]:
        x, value = it.x, it.value
        if it.of is Of.POWER or top is not None:
            top = min(top or 20, 20) if it.of is Of.POWER else top
            at = range(top + 1)
            each = [
                z3.Implies(x == n, value == _constant(exactly(it.of, n, self.base))) for n in at
            ]
            return [x <= top, x >= 0 if it.of is Of.POWER else z3.Implies(x < 0, value == 0), *each]
        if it.of is Of.ROOT:
            return [z3.If(x <= 0, value == 0, z3.And(value >= 0, _is_root(x, value)))]
        x = x if it.of is Of.BITS else x - 1
        digits = [
            z3.Implies(z3.And(x >= 2**i, x < 2 ** (i + 1)), value == i + 1) for i in range(65)
        ]
        return [z3.Implies(x <= 0, value == 0), *digits]


def _digits(formula: Any) -> Iterator[Any]:
    """The digits of sizes in it that are not within other ones."""
    left, seen = [formula], set()
    while left:
        it = left.pop()
        if it.get_id() in seen:
            continue
        seen.add(it.get_id())
        if z3.is_app(it) and it.decl().eq(DIGITS) and not any(map(_has_digits, it.children())):
            yield it
        left += it.children()


def _has_digits(formula: Any) -> bool:
    return next(_digits(formula), None) is not None


def _constant(value: Any) -> Any:
    return z3.RealVal(str(value)) if isinstance(value, Fraction) else z3.IntVal(value)


def _is_root(x: Any, value: Any) -> Any:
    return z3.And(value * value <= x, x < (value + 1) * (value + 1))


def _is_half(of: Of, a: Any, b: Any) -> Any:
    """Whether the logarithm of ``a`` is less than that of ``b`` by 1 at least."""
    if of is Of.BITS:
        return z3.And(b >= 1, 2 * a <= b)
    return z3.And(b >= 2, 2 * a <= b + 1)
