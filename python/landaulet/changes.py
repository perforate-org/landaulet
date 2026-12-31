"""How much of a value was not in another, by what `Values` tells that they hold: a tuple for what has
an order, a frozenset for what has none, and before either its kind or its name."""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any

# One in so many is.
_MANY = 8


def fresh(before: Any, after: Any) -> int:
    """The elements of the one after that would have to be told to whoever knows the one before."""
    if before == after:
        return 0
    if _is_named(before) and _is_named(after) and before[0] == after[0]:
        return fresh(before[1], after[1])
    if isinstance(before, frozenset) and isinstance(after, frozenset):
        return size(after - before)
    if _is_named(after) or not (type(before) is type(after) is tuple):
        return size(after)
    return _fresh_in_order(before, after)


def size(held: Any) -> int:
    """How many elements there are."""
    if _is_named(held):
        return size(held[1])
    return sum(map(size, held)) if isinstance(held, (tuple, frozenset)) else 1


def fresh_text(before: Sequence[Any], after: Sequence[Any]) -> int:
    """The same for a text or bytes."""
    start, end = _same_ends(before, after)
    return len(after) - start - end


def _is_named(held: Any) -> bool:
    return type(held) is tuple and len(held) == 2 and isinstance(held[0], (type, str))


def _fresh_in_order(before: tuple[Any, ...], after: tuple[Any, ...]) -> int:
    start, end = _same_ends(before, after)
    ways = [size(after[start : len(after) - end])]
    if len(before) == len(after):
        ways.append(_fresh_in_places(before, after))
    if after and after[0] in before:
        # Moved on: some are gone from the start, and some are new at the end.
        ways.append(_fresh_in_places(before[before.index(after[0]) :], after))
    return min(ways)


def _fresh_in_places(before: tuple[Any, ...], after: tuple[Any, ...]) -> int:
    """The same if all that are left are in the same places, with something else in some."""
    changed = sum(fresh(one, other) for one, other in zip(before, after) if one != other)
    # Which ones they are is as much to tell as what they are, if they are many.
    if changed * _MANY > size(after):
        return size(after)
    return changed + size(after[len(before) :])


def _same_ends(before: Sequence[Any], after: Sequence[Any]) -> tuple[int, int]:
    """How many are the same at the start, and of the others at the end."""
    most = min(len(before), len(after))
    start = next((at for at in range(most) if before[at] != after[at]), most)
    most -= start
    end = next((at for at in range(most) if before[-1 - at] != after[-1 - at]), most)
    return start, end
