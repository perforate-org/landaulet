"""The sequences in what a function is given: reading them, and putting others in their place."""

from __future__ import annotations

import copy
import inspect
import math
from array import array
from collections import deque
from collections.abc import Callable, Iterator, Mapping
from functools import partial
from typing import Any

from .values import PLAIN

Given = dict[str, dict[str, Any]]
"""By the name of each sequence, its values by what kind they are of: ``{"xs": {"integers": [1]}}``."""

# How far within the arguments to look, and at how many sequences.
_DEEPEST = 3
_MOST = 6
_WHOLE = range(-(1 << 63), 1 << 63)


class _Found:
    """A sequence, and how to put another in its place."""

    def __init__(self, name: str, value: Any, put: Callable[[Any], None]) -> None:
        self.name = name
        self.value = value
        self._put = put

    def replace(self, values: Mapping[str, Any]) -> None:
        ((kind, new),) = values.items()
        if kind == "ranks":
            ordered = sorted(self.value)
            new = [_another(ordered[rank]) for rank in new]
        if isinstance(self.value, (list, bytearray, array)):
            # In place: what else refers to it sees it too.
            same = self.value
            same[:] = array(same.typecode, new) if isinstance(same, array) else new
        elif isinstance(self.value, deque):
            self.value.clear()
            self.value.extend(new)
        else:
            self._put(type(self.value)(new))


def _another(value: Any) -> Any:
    return value if type(value) in PLAIN else copy.deepcopy(value)


def read(function: Callable[..., Any], arguments: tuple[Any, ...]) -> Given:
    """The sequences in the arguments of a function."""
    given = ((it.name, _values(it.value)) for it in _found(function, list(arguments)))
    return {name: values for name, values in given if values is not None}


def replaced(
    function: Callable[..., Any], arguments: tuple[Any, ...], given: Given
) -> tuple[Any, ...]:
    """The arguments with other values in the sequences named."""
    new = list(arguments)
    for it in _found(function, new):
        if it.name in given:
            it.replace(given[it.name])
    return tuple(new)


def _found(function: Callable[..., Any], arguments: list[Any]) -> list[_Found]:
    found: list[_Found] = []
    seen: set[int] = set()
    names = _names(function, len(arguments))
    for at, (name, value) in enumerate(zip(names, arguments)):
        within = _within(name, value, partial(arguments.__setitem__, at), 0)
        for it in within:
            # The same list twice is one sequence.
            if len(found) < _MOST and id(it.value) not in seen:
                seen.add(id(it.value))
                found.append(it)
    return found


def _names(function: Callable[..., Any], count: int) -> list[str]:
    try:
        named = inspect.signature(function).parameters.values()
    except (TypeError, ValueError):
        named = {}.values()
    plain = (inspect.Parameter.POSITIONAL_ONLY, inspect.Parameter.POSITIONAL_OR_KEYWORD)
    names = [it.name for it in named if it.kind in plain][:count]
    return names + [f"argument {at + 1}" for at in range(len(names), count)]


def _within(
    name: str, value: Any, put: Callable[[Any], None], depth: int
) -> Iterator[_Found]:
    if isinstance(value, (str, bytes, bytearray, list, tuple, array, deque)):
        if len(value) > 1:
            yield _Found(name, value, put)
    elif depth < _DEEPEST:
        for shown, it, put_in in _parts(name, value):
            yield from _within(shown, it, put_in, depth + 1)


def _parts(name: str, value: Any) -> list[tuple[str, Any, Callable[[Any], None]]]:
    """What a dictionary or an object holds, by its name, and how to put another there."""
    if isinstance(value, dict):
        named = [(key, it) for key, it in value.items() if type(key) is str]
        return [(f"{name}[{key!r}]", it, partial(value.__setitem__, key)) for key, it in named]
    if callable(value):
        return []
    attributes = getattr(value, "__dict__", {}).items()
    return [(f"{name}.{key}", it, partial(setattr, value, key)) for key, it in attributes]


def _values(value: Any) -> dict[str, Any] | None:
    """None if they cannot be sorted."""
    if isinstance(value, str):
        return {"text": value}
    kinds = set(map(type, value))
    if kinds == {int} and all(it in _WHOLE for it in value):
        return {"integers": list(value)}
    if kinds <= {int, float} and all(map(math.isfinite, value)):
        return {"numbers": list(map(float, value))}
    try:
        ordered = sorted(value)
        # How many come before each. The same ones have the same rank.
        ranks = [_rank(ordered, it) for it in value]
    except TypeError:
        return None
    return {"ranks": ranks}


def _rank(ordered: list[Any], value: Any) -> int:
    low, high = 0, len(ordered)
    while low < high:
        middle = (low + high) // 2
        if ordered[middle] < value:
            low = middle + 1
        else:
            high = middle
    return low
