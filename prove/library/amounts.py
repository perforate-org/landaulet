"""What a function takes for something of certain sizes, by what is proved of it."""

from __future__ import annotations

import math

from function import Function
from terms import Of, Term
from values import Most, Needs, Number, Unsupported
from walk import Way


def size_of(sizes: Most, name: str) -> Number:
    if name not in sizes:
        raise Unsupported(f"the size `{name}` of something")
    return sizes[name]


def amount(way: Way, function: Function, sizes: Most) -> Number:
    """The most that a function takes for sizes that are no larger than these.

    What a bound takes away is left out, so that what remains only grows with each size.
    """
    proved = way.memory.program.proved.get(function.name)
    if function is way.function:
        raise Unsupported("a function that the standard library calls within itself")
    if proved is None:
        raise Needs(function.name)
    total: Number = 0
    for term, by in proved.bound.items():
        if by <= 0:
            continue
        product: Number = math.ceil(by)
        if term.of:
            product = product * _digits(way, function, term, sizes)
        for name in term.sizes:
            product = product * size_of(sizes, name)
        total = total + product
    return total


def _digits(way: Way, function: Function, term: Term, sizes: Most) -> Number:
    """A logarithm, rounded up as digits are."""
    if Of(term.of) not in (Of.BITS, Of.CEILING) or len(term.args) != 1:
        raise Unsupported(f"more than products and logarithms in what `{function.name}` takes")
    return way.world.digits(size_of(sizes, term.args[0]))
