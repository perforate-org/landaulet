"""The terms that a bound is made of."""

from __future__ import annotations

import itertools
import math
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from enum import Enum
from fractions import Fraction
from typing import Any


class Of(Enum):
    """A function of one size ``x``, or of how far apart two are. Whole numbers all but the last."""

    BITS = "bits"  # the binary digits of x: log2(x) rounded down, and 1, but 0 for 0
    CEILING = "ceiling"  # log2(x) rounded up, and 0 for 0
    ROOT = "root"  # the square root, rounded down
    POWER = "power"  # a base to the x


def exactly(of: Of, x: int, base: Fraction | None) -> Any:
    x = int(x)
    if of is Of.POWER:
        return base**x
    x = max(x, 0)
    if of is Of.ROOT:
        return math.isqrt(x)
    return (x if of is Of.BITS else max(x - 1, 0)).bit_length()


@dataclass(frozen=True, order=True)
class Term:
    """The product of some sizes, and of a function of one or of the difference of two."""

    sizes: tuple[str, ...] = ()
    of: str | None = None
    args: tuple[str, ...] = ()

    def at(self, sizes: Mapping[str, int], base: Fraction | None) -> Fraction:
        value = Fraction(math.prod(sizes[it] for it in self.sizes))
        if self.of:
            value *= exactly(Of(self.of), apart([sizes[it] for it in self.args]), base)
        return value


def apart(args: list[Any]) -> Any:
    return args[0] - args[1] if len(args) > 1 else args[0]


# A formula: terms with what each is taken by.
Formula = dict[Term, Fraction]


def total(formula: Formula, sizes: Mapping[str, int], base: Fraction | None) -> Fraction:
    return sum((by * term.at(sizes, base) for term, by in formula.items()), Fraction(0))


@dataclass(frozen=True)
class Family:
    """Formulas that grow alike: ``n^degree``, times a logarithm or a root, or ``base^n``."""

    degree: int = 0
    of: tuple[Of, ...] = ()
    base: Fraction | None = None

    def __str__(self) -> str:
        if self.base:
            return f"{float(self.base):g}^n"
        sizes = {0: "", 1: "n"}.get(self.degree, f"n^{self.degree}")
        of = "sqrt(n)" if Of.ROOT in self.of else "log2(n)" if self.of else ""
        return " * ".join(filter(None, [sizes, of])) or "1"

    def terms(self, names: list[str], *, within: bool) -> list[Term]:
        """Its terms in these sizes. Within a function there may be a few more than in its bound."""
        degree = max(self.degree, 1) if within and Of.ROOT in self.of else self.degree
        plain = [Term(it) for it in _products(names, degree)]
        args = [(it,) for it in names]
        if within and self.degree == 0 and Of.ROOT not in self.of and not self.base:
            args += itertools.permutations(names, 2)
        functions = [
            Term(sizes, of.value, it)
            for sizes in _products(names, self.degree)
            for it in args
            for of in ((Of.POWER,) if self.base else self.of)
            if set(sizes) <= set(it)
        ]
        return plain + functions


def _products(names: list[str], degree: int) -> Iterable[tuple[str, ...]]:
    each = range(degree + 1)
    return (it for d in each for it in itertools.combinations_with_replacement(names, d))
