"""What locals hold. A number is an ``int`` or a z3 term.

What is behind a shared reference or in a box stands for the reference itself, as nothing changes it as
long as it is borrowed. One that may be written through is a ``Ref`` and says where that is.
"""

from __future__ import annotations

from dataclasses import dataclass, field, replace
from enum import Enum
from typing import Any

from kinds import Field, Type
from places import Part

Number = Any

# The most that the elements of something hold, by name: ``powers.len``, or "" for a plain number.
# What is not in it may be any number.
Most = dict[str, Number]


class Unsupported(Exception):
    """Something in the program that is not understood."""


class Needs(Exception):
    """What a function takes has to be known first."""


@dataclass(frozen=True)
class Coll:
    """Anything that has a length: a slice, a ``Vec``, a text, a map."""

    len: Number
    each: Most = field(default_factory=dict)
    # Its elements from ``start`` on, where they are known.
    items: list[Any] | None = None
    start: int = 0


@dataclass(frozen=True)
class Made:
    """A struct, an enum or a tuple, of which the fields in ``own`` were set.

    The others have their names after ``label``, and may be anything. Without a label it has no others.
    """

    label: str = ""
    own: dict[Field, Any] = field(default_factory=dict)
    variant: str | None = None

    def but(self, at: Field, value: Any) -> Made:
        return replace(self, own=self.own | {at: value})


@dataclass(frozen=True)
class Code:
    """A function or a closure that holds nothing, given as a value."""

    type: Type


@dataclass(frozen=True)
class Hidden:
    """Something behind a ``dyn``, with the type that it has."""

    value: Any
    type: Type


class Pace(Enum):
    """What an iterator gives of what is left."""

    EACH = "each"
    # It may pass over some.
    SOME = "some"


@dataclass(frozen=True)
class Iter:
    """An iterator: how many are left at most, and what they hold.

    ``due`` is what the functions in it still take for all that is left, and ``None`` if it has none.
    """

    left: Number
    each: Most = field(default_factory=dict)
    due: Number | None = None
    pace: Pace = Pace.EACH
    of: Coll | None = None
    # The parts of an item that may be written through, each with where the elements are.
    borrows: tuple[tuple[tuple[Part, ...], Ref], ...] = ()

    @property
    def owed(self) -> Number:
        return 0 if self.due is None else self.due


@dataclass(frozen=True)
class At:
    """An element, by its place."""

    index: Number


@dataclass(frozen=True)
class Ref:
    """Where something is: in which local or cell, and in what part of it."""

    root: str
    path: tuple[Part | At, ...] = ()

    def then(self, *steps: Part | At) -> Ref:
        return Ref(self.root, (*self.path, *steps))


def join(*names: str) -> str:
    return ".".join(filter(None, names))


def under(each: Most, name: str) -> Most:
    """What stands below this name, by the rest of the name."""
    if not name:
        return dict(each)
    found = {it[len(name) + 1 :]: size for it, size in each.items() if it.startswith(name + ".")}
    return found | ({"": each[name]} if name in each else {})


def prefixed(each: Most, name: str) -> Most:
    return {join(name, it): size for it, size in each.items()}
