"""In which order bounds are looked for, and for how long."""

from __future__ import annotations

import re
import time
from collections.abc import Callable, Iterable
from dataclasses import dataclass
from fractions import Fraction

from attempt import End
from mir import Function
from prover import Prover
from rows import Proved
from terms import Family, Of, Term

# What bounds are looked for, one after the other, if nothing is known of how a function grows.
LADDER = [
    Family(0),
    Family(0, (Of.BITS, Of.CEILING)),
    Family(1),
    Family(1, (Of.BITS, Of.CEILING)),
    Family(2),
    Family(3),
    Family(0, base=Fraction(2)),
]


def each_logarithm(family: Family) -> list[Family]:
    """The family with one way to round logarithms at a time, which is quicker, and then with both."""
    if len(family.of) < 2:
        return [family]
    alone = [Family(family.degree, (it,), family.base) for it in family.of]
    return [*alone, family]


@dataclass
class Try:
    """A family of formulas to look in, and which of its terms a bound may have."""

    family: Family
    allowed: Callable[[Term], bool]


@dataclass
class Hint:
    """How a function is measured to grow."""

    family: Family
    # The highest power of each size.
    powers: dict[str, int]

    def allows(self, term: Term) -> bool:
        return set(term.args) <= set(self.powers) and all(
            term.sizes.count(it) <= self.powers.get(it, 0) for it in set(term.sizes)
        )


def read_order(order: str) -> Hint:
    """The family of a formula with one term, and the sizes in it."""
    powers: dict[str, int] = {}
    of: tuple[Of, ...] = ()
    base = None
    for factor in order.split(" * "):
        if found := re.fullmatch(r"(log2|sqrt)\((.+?)\)(?:\^.*)?", factor):
            of = (Of.ROOT,) if found[1] == "sqrt" else (Of.BITS, Of.CEILING)
            powers.setdefault(found[2], 0)
        elif found := re.fullmatch(r"([\d.]+)\^([a-z_].*)", factor):
            base = Fraction(found[1])
            powers.setdefault(found[2], 0)
        elif found := re.fullmatch(r"([A-Za-z_][\w.]*)(?:\^([\d.]+))?", factor):
            powers[found[1]] = powers.get(found[1], 0) + int(float(found[2] or 1) + 0.999)
    return Hint(Family(sum(powers.values()), of, base), powers)


def rank(family: Family) -> tuple[bool, int, bool]:
    return family.base is not None, family.degree, bool(family.of)


def plan(function: Function, orders: list[str]) -> Iterable[Try]:
    """What to look for, one after the other."""
    least = (False, 0, False)
    if orders:
        hint = max(map(read_order, orders), key=lambda it: rank(it.family))
        local = {name: it for it, name in function.names.items()}
        hint.powers = {
            ".".join([local.get(head, head), *rest]): power
            for name, power in hint.powers.items()
            for head, *rest in [name.split(".")]
        }
        least = rank(hint.family)
        base = hint.family.base
        # A base that was measured is rounded, maybe down, where no bound can be.
        bases = [base, base + Fraction(1, 1000)] if base else [None]
        families = (Family(hint.family.degree, hint.family.of, it) for it in bases)
        yield from (Try(it, hint.allows) for it in families)
    yield from (Try(it, lambda term: True) for it in LADDER if rank(it) >= least)


def search(
    prover: Prover, tries: Iterable[Try], until: float
) -> tuple[Proved | None, dict[str, str]]:
    """The first bound found, and why there was none in each family before."""
    each = [Try(family, it.allowed) for it in tries for family in each_logarithm(it.family)]
    ends: list[End] = []
    # No more than a third of the time for one, as that may find nothing in all of it.
    for one in each:
        found = prover.search(one.family, one.allowed, _share(until, 3), thorough=False)
        if found.proved:
            return found.proved, _told(each, ends)
        ends.append(found.end)
    # Those with a logarithm take the longest by far, and would leave no time for the others.
    again = [it for it, end in zip(each, ends) if end is End.UNROUND and not it.family.of]
    for at, one in enumerate(again):
        share = _share(until, min(len(again) - at, 3))
        found = prover.search(one.family, one.allowed, share, thorough=True)
        if found.proved:
            return found.proved, _told(each, ends)
        ends[each.index(one)] = found.end
    return None, _told(each, ends)


def _share(until: float, parts: int) -> float:
    """When a part of the time left is over."""
    now = time.monotonic()
    return now + (until - now) / parts


def _told(each: list[Try], ends: list[End]) -> dict[str, str]:
    return {str(it.family): end.value for it, end in zip(each, ends)}
