"""Sums and products of formulas that are no smaller than what they stand for."""

from __future__ import annotations

from collections.abc import Iterable, Iterator
from fractions import Fraction

from terms import Formula, Of, Term

ONE: Formula = {Term(): Fraction(1)}


def added(parts: Iterable[Formula]) -> Formula:
    total: Formula = {}
    for part in parts:
        for term, by in part.items():
            total[term] = total.get(term, Fraction(0)) + by
    return total


def largest(parts: Iterable[Formula]) -> Formula:
    """A formula that none of these is above."""
    total: Formula = {}
    for part in parts:
        for term, by in part.items():
            total[term] = max(total.get(term, Fraction(0)), by)
    return total


def product(a: Formula, b: Formula) -> Formula:
    return added(_product_of(one, other, a[one] * b[other]) for one in a for other in b)


def _product_of(a: Term, b: Term, by: Fraction) -> Formula:
    of, sizes = (a, [*a.sizes, *b.sizes]) if a.of else (b, [*a.sizes, *b.sizes])
    if a.of and b.of:
        # A term has room for one function. A size is not below its own logarithm.
        sizes += b.args[:1]
        of = a
    return {Term(tuple(sorted(sizes)), of.of, of.args): by}


def function_of(kind: str, of: Formula) -> Formula:
    """What a logarithm or a root of something that is no more than this is no more than."""
    if len(of) == 1:
        ((term, by),) = of.items()
        if by == 1 and len(term.sizes) == 1 and not term.of:
            return {Term((), kind, term.sizes): Fraction(1)}
    if kind == Of.ROOT.value:
        return of
    # A sum and a product have no more digits than their parts have together.
    return added(part for term, by in of.items() for part in _digits(term, by))


def _digits(term: Term, by: Fraction) -> Iterator[Formula]:
    if by > 1:
        yield {Term(): Fraction((-(-by.numerator // by.denominator)).bit_length())}
    for size in (*term.sizes, *term.args[:1]):
        yield {Term((), Of.BITS.value, (size,)): Fraction(1)}
    if not term.sizes and not term.of and by <= 1:
        yield ONE
