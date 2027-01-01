"""Writes a bound as landaulet reads it."""

from __future__ import annotations

import math
import re
from collections import Counter
from collections.abc import Callable, Mapping
from fractions import Fraction

from terms import Formula, Of, Term

# A longer formula is written shorter, though that makes it larger.
MOST_TERMS = 12

# How a bound is written for landaulet: with logarithms and roots that are not rounded. Of each, what
# it is at most if it adds, and at least if it takes off, where the size is 1 or more.
WRITTEN: dict[Of, tuple[Callable[[str], str], int, int]] = {
    Of.BITS: (lambda x: f"log2({x})", 1, 0),
    Of.CEILING: (lambda x: f"log2({x})", 1, 0),
    Of.ROOT: (lambda x: f"sqrt({x})", 0, -1),
}


def written(formula: Formula, base: Fraction | None, called: Callable[[str], str]) -> str:
    """A formula that landaulet reads, which is nowhere below this one for sizes of 1 or more."""
    terms: dict[str, Fraction] = {}
    formula = _shorter(formula) if len(formula) > MOST_TERMS else formula

    def add(factors: list[str], by: Fraction) -> None:
        name = " * ".join(factors)
        terms[name] = terms.get(name, Fraction(0)) + by

    for term, by in formula.items():
        sizes = [
            called(it) + (f"^{count}" if count > 1 else "")
            for it in dict.fromkeys(term.sizes)
            for count in [term.sizes.count(it)]
        ]
        if term.of == Of.POWER.value:
            add([*sizes, f"{float(base):g}^{called(term.args[0])}"], by)
        elif term.of:
            write, above, below = WRITTEN[Of(term.of)]
            add([*sizes, write(called(term.args[0]))], by)
            add(sizes, by * (above if by > 0 else below))
        else:
            add(sizes, by)
    return _sum(terms)


def _shorter(formula: Formula) -> Formula:
    """One of fewer terms that is not below it for sizes of 1 or more.

    Where a term has all factors of another it is no smaller than that, and can stand for it too.
    """
    kept: Formula = {}
    for term, by in sorted(formula.items(), key=lambda it: -_factors(it[0]).total()):
        over = next((it for it in kept if _factors(term) <= _factors(it)), term)
        if by > 0:
            kept[over] = kept.get(over, Fraction(0)) + by
    return kept


def _factors(term: Term) -> Counter[tuple[str, ...]]:
    return Counter([*((it,) for it in term.sizes), *([(term.of, *term.args)] if term.of else [])])


def _sum(terms: Mapping[str, Fraction]) -> str:
    """The terms in a row, each taken by a number that is rounded up where it has to be."""
    numbers = [(name, math.ceil(by * 10_000) / 10_000) for name, by in sorted(terms.items())]
    # The one without a size last, as people write it.
    numbers.sort(key=lambda it: it[0] == "")
    each = [_signed(name, by) for name, by in numbers if by]
    # A minus stands alone only between two terms.
    return re.sub(r"^\+ |^(-) ", r"\1", " ".join(each)) or "0"


def _signed(name: str, by: float) -> str:
    number = f"{abs(by):.10g}"
    factors = [name] if name and number == "1" else [number, name] if name else [number]
    return ("- " if by < 0 else "+ ") + " * ".join(factors)
