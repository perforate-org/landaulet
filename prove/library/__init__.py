"""What the standard library's functions do to sizes, and how many steps they take.

One whose time depends on no size takes no step, also where that holds on average over many calls, as
for ``Vec::push``. One that goes over the elements of something takes a step for each, one that searches
what is sorted as many as there are comparisons, and ``sort`` ``n * (log2(n) + 1)`` comparisons.
What compares, copies or shows an element takes what that takes. What is not listed is not understood.
"""

from library import (
    adaptors,
    amounts,
    conversions,
    maps,
    nexts,
    options,
    ordering,
    scalars,
    sequences,
    showing,
    slices,
    taking,
    texts,
    turns,
)
from library.asked import call
from library.costs import drop

__all__ = [
    "adaptors",
    "amounts",
    "call",
    "conversions",
    "drop",
    "maps",
    "nexts",
    "options",
    "ordering",
    "scalars",
    "sequences",
    "showing",
    "slices",
    "taking",
    "texts",
    "turns",
]
