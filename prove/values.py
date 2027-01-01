"""What locals hold: numbers, and things that have a size. A number is an ``int`` or a z3 term."""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Any

import z3

from mir import BITS, Function

Number = Any

ELEMENT = rf"({'|'.join([*BITS, 'bool'])})"


class Unsupported(Exception):
    """Something in the program that is not understood."""


@dataclass(frozen=True)
class Slice:
    len: Number
    items: list[Any] | None = None
    start: int = 0


@dataclass(frozen=True)
class Range:
    start: Number
    end: Number


@dataclass(frozen=True)
class Iter:
    left: Number
    of: Slice | None = None


@dataclass(frozen=True)
class Vec:
    len: Number
    items: tuple[Any, ...] | None = None


@dataclass(frozen=True)
class Ref:
    """A borrowed local."""

    local: str


@dataclass(frozen=True)
class Element:
    """A borrowed element."""

    value: Any


@dataclass(frozen=True)
class Maybe:
    """An ``Option`` of which it is known which one it is."""

    is_some: bool
    value: Any = None


SIZED: list[tuple[re.Pattern[str], type, tuple[str, ...]]] = [
    (re.compile(rf"&(?:mut )?\[{ELEMENT}\]"), Slice, ("len",)),
    (re.compile(rf"std::vec::Vec<{ELEMENT}>"), Vec, ("len",)),
    (re.compile(rf"std::slice::Iter<'_, {ELEMENT}>"), Iter, ("left",)),
    (re.compile(r"(?:std|core)::ops::Range<usize>"), Range, ("start", "end")),
]


def sized(type_: str) -> tuple[type, tuple[str, ...]] | None:
    """The class of values of this type, and the sizes that they have."""
    return next(((made, sizes) for it, made, sizes in SIZED if it.fullmatch(type_)), None)


def element(type_: str) -> str:
    """The type of what a slice holds."""
    found = re.search(rf"\[{ELEMENT}\]", type_)
    if not found:
        raise Unsupported(f"an element of {type_}")
    return found[1]


def sizes(local: str, value: Any) -> dict[str, Number]:
    """The numbers that tell how large a value is, by name."""
    for _, made, names in SIZED:
        if isinstance(value, made):
            return {f"{local}.{name}": getattr(value, name) for name in names}
    if isinstance(value, bool):
        return {local: int(value)}
    if z3.is_bool(value):
        return {local: z3.If(value, 1, 0)}
    return {local: value} if isinstance(value, int) or z3.is_expr(value) else {}


def all_sizes(locals_: list[str], values: list[Any]) -> dict[str, Number]:
    return {k: v for it, value in zip(locals_, values) for k, v in sizes(it, value).items()}


def sizes_at(function: Function, at: str, state: dict[str, Any]) -> dict[str, Number]:
    """The sizes that a bound may speak of there."""
    kept = [it for it in function.needed(at) if it in function.telling]
    return all_sizes(kept, [state[it] for it in kept])
