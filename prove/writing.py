"""Writes a bound as landaulet reads it."""

from __future__ import annotations

import math
import re
from collections.abc import Callable, Mapping
from fractions import Fraction

from terms import Formula, Of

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
