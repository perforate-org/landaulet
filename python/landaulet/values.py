"""Telling values apart by what they hold."""

from __future__ import annotations

import types
from array import array
from collections import deque
from collections.abc import Collection, Iterator
from typing import Any

from .changes import fresh, fresh_text

PLAIN = frozenset({int, float, complex, str, bytes, bool, type(None), type(Ellipsis)})
"""The types whose values are equal by what they hold, and hold nothing else."""

# How much of one value is looked at in any case. What a larger one holds is not told.
_MOST_WITHIN = 300
# How much is looked at in all.
_MOST_LOOKED_AT = 5_000_000
# How much more is, for larger values, and what part of what is left of that one may take.
_MOST_SPARED = 2_000_000
_SPARED_AT_ONCE = 200
# How many plain values in a list, a set or a dictionary are as quick to look at as another value.
_AT_ONCE = 64
# What a program does not change, as a rule, and what is no part of the state it is in.
FIXED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, types.MethodType, type)
# Py_TPFLAGS_HEAPTYPE, which every class written in Python has.
_IS_HEAP_TYPE = 1 << 9
_POINTER = tuple.__itemsize__
# The number that stands for a result of None.
_NOTHING = 0


class Missing:
    """Stands for a variable that is not set."""


class Enough(BaseException):
    """There are too many calls to look at all of them."""


class _Unreadable(Exception):
    """A value does not show what it holds."""


class Values:
    """A number for each value, the same for those that hold the same."""

    def __init__(self) -> None:
        self._numbers: dict[Any, int] = {(type(None), None): _NOTHING}
        # Objects told apart by where they lie, which nothing else may take over.
        self._kept: list[Any] = []
        self._left = _MOST_LOOKED_AT
        self._spared = _MOST_SPARED
        self._within = 0
        self._elements = 0
        # How many elements each holds, by its number, if not one.
        self.held: dict[int, int] = {}
        # How many of them were not in the value that was in the same place before, by its number.
        self.fresh: dict[int, int] = {}
        # What was last in each place, and which came after which in any.
        self._last: dict[Any, tuple[int, Any]] = {}
        self._followed: set[tuple[int, int]] = set()

    def number(self, value: Any, place: Any = None) -> int | None:
        """None if the value does not show what it holds, or holds too much. The place is where it
        was found, if others are found there too."""
        self._elements = 0
        try:
            held = self._read(value)
        except (_Unreadable, RecursionError):
            return None
        number = self._numbers.setdefault(held, len(self._numbers))
        elements = len(value) if type(value) in (str, bytes) else self._elements
        if elements != 1:
            self.held[number] = elements
        if place is not None:
            self._follow(place, number, held)
        return number

    def made(self, of: tuple[Any, ...], elements: int, given: int | None) -> int:
        """A number for what cannot be read, but is made of some values in some way, and holds so
        many elements. If of all these only one is not as it was before, that one is given."""
        number = self._numbers.setdefault(("made", of), len(self._numbers))
        self.held[number] = elements
        if given in self.fresh:
            self.fresh[number] = min(elements, self.fresh[given])
        return number

    def _read(self, value: Any) -> Any:
        most = _MOST_WITHIN + self._spared // _SPARED_AT_ONCE
        self._within = most
        try:
            return self._held(value, {})
        finally:
            more = max(most - self._within - _MOST_WITHIN, 0)
            self._spared -= more
            self._left += more

    def _follow(self, place: Any, number: int, held: Any) -> None:
        before = self._last.get(place)
        self._last[place] = (number, held)
        if before is None or before[0] == number or (before[0], number) in self._followed:
            return
        self._followed.add((before[0], number))
        kind, whole = held
        is_text = kind in (str, bytes) and before[1][0] is kind
        count = fresh_text(before[1][1], whole) if is_text else fresh(before[1], held)
        self.fresh[number] = min(count, self.fresh.get(number, count))

    def _held(self, value: Any, around: dict[int, int]) -> Any:
        """What a value holds, in a form that can be compared and hashed."""
        self._look_at(1)
        kind = type(value)
        if kind in PLAIN:
            self._elements += 1
            # With its type: 1 and True are equal.
            return (kind, value)
        if isinstance(value, FIXED):
            self._kept.append(value)
            self._elements += 1
            return ("at", id(value))
        if id(value) in around:
            return ("around", around[id(value)])
        around[id(value)] = len(around)
        held = self._parts(value, around)
        del around[id(value)]
        return (kind, held)

    def _look_at(self, much: int) -> None:
        self._within -= much
        self._left -= much
        if self._left < 0:
            raise Enough
        if self._within < 0:
            raise _Unreadable

    def _parts(self, value: Any, around: dict[int, int]) -> Any:
        def each(values: Collection[Any]) -> tuple[Any, ...]:
            kinds = tuple(map(type, values))
            if PLAIN.issuperset(kinds):
                self._elements += len(kinds)
                self._look_at(len(kinds) // _AT_ONCE)
                return tuple(zip(kinds, values))
            return tuple(self._held(it, around) for it in values)

        if isinstance(value, (list, tuple, deque, array)):
            held: Any = each(value)
        elif isinstance(value, (set, frozenset)):
            held = frozenset(each(value))
        elif isinstance(value, dict):
            held = frozenset(zip(each(value.keys()), each(value.values())))
        elif isinstance(value, (bytearray, memoryview, range)):
            held = bytes(value) if not isinstance(value, range) else repr(value)
            self._elements += len(value)
        else:
            return tuple(self._attributes(value, around))
        attributes = getattr(value, "__dict__", None)
        return (held, self._held(attributes, around)) if attributes else held

    def _attributes(self, value: Any, around: dict[int, int]) -> Iterator[Any]:
        kind = type(value)
        slots = [
            slot
            for part in kind.__mro__
            for slot, it in vars(part).items()
            if isinstance(it, types.MemberDescriptorType)
        ]
        held = {slot: getattr(value, slot) for slot in slots if hasattr(value, slot)}
        # An object of a class written in Python has room for its slots, its attributes and what
        # refers to it weakly. In any more there is what only C can read, as in any other class.
        room = object.__basicsize__ + (len(slots) + 2) * _POINTER
        if not kind.__flags__ & _IS_HEAP_TYPE or kind.__basicsize__ > room:
            raise _Unreadable
        if not hasattr(value, "__dict__") and not slots:
            raise _Unreadable
        held.update(getattr(value, "__dict__", {}))
        for name in sorted(held):
            yield (name, self._held(held[name], around))
