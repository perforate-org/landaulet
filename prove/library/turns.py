"""Iterators: where they come from, what is put around them, and one step of them."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

import iterators
from kinds import Type
from library.asked import Asked, iterator, known
from library.options import holds, inner
from places import Part
from structure import RANGES, behind
from values import Coll, Iter, Made, Number, Pace, Ref, Unsupported, prefixed, under


def ready(asked: Asked, made: Iter, to: Type | None = None) -> Iter:
    """An iterator with a size for everything that an item of its type has."""
    item = iterators.item(asked.memory.program, behind(to or asked.to))
    if item is None:
        return made
    each = asked.memory.filled(item, made.each)
    numbers = {it: size for it, size in made.each.items() if it not in each}
    return replace(made, each=each | numbers)


def iter_of(asked: Asked, at: int = 0) -> Iter:
    """What ``into_iter`` makes of an argument."""
    value, type_ = asked.held(at), asked.type(at)
    if isinstance(value, Iter):
        return value
    if isinstance(value, Coll):
        ref = asked.args[at]
        borrows = (((), ref),) if isinstance(ref, Ref) and type_.name != "str" else ()
        known_ = value if value.items is not None and not borrows else None
        return Iter(value.len, value.each, None, Pace.EACH, known_, borrows)
    if type_.name in RANGES and isinstance(value, Made):
        return _counted(asked, value, type_)
    if type_.name in ("Option", "Result"):
        return _single(asked, at)
    raise Unsupported(f"an iterator over a `{type_}`")


def _single(asked: Asked, at: int) -> Iter:
    if not holds(asked, at):
        return Iter(0, {})
    value, of = inner(asked, at)
    if isinstance(value, Ref):
        raise Unsupported("an iterator over what is in an `Option` to write to")
    return Iter(1, asked.memory.sizes(of, value))


def ends(asked: Asked, value: Made, type_: Type) -> tuple[Number, Number]:
    """Where a range starts and where it stops, which is no longer in it."""
    of = type_.args[0]
    if of.name not in iterators.COUNTED:
        raise Unsupported(f"a turn of a `{type_}`")
    start, end = (asked.memory.part(value, type_, Part(("", it), of)) for it in (0, 1))
    return start, end + 1 if type_.name == "RangeInclusive" else end


def _counted(asked: Asked, value: Made, type_: Type) -> Iter:
    start, end = ends(asked, value, type_)
    left = end - start if asked.choose(start < end) else 0
    return Iter(left, {"": end})


@known("IntoIterator::into_iter")
def _into(asked: Asked) -> Any:
    if asked.type().name in RANGES:
        return asked.held()
    return ready(asked, iter_of(asked))


NAMES = ("Vec", "[]", "VecDeque", "BTreeMap", "BTreeSet", "HashMap", "HashSet", "Option")


@known(*(f"{of}::{it}" for of in NAMES for it in ("iter", "iter_mut")))
def _over(asked: Asked) -> Any:
    return ready(asked, iter_of(asked))


@known(*(f"{of}::{it}" for of in NAMES for it in ("keys", "values", "into_keys", "into_values")))
def _half(asked: Asked) -> Any:
    made = iter_of(asked)
    name = "0" if asked.call.name.endswith("keys") else "1"
    return ready(asked, replace(made, each=under(made.each, name), of=None))


@known(*(f"{of}::drain" for of in ("Vec", "VecDeque")))
def _drained(asked: Asked) -> Any:
    if asked.type(1).name != "RangeFull":
        raise Unsupported("a part of a vector taken out")
    made = Iter(asked.coll().len, asked.coll().each)
    asked.put(asked.memory.empty(asked.type()))
    return ready(asked, made)


@known("[]::windows", "[]::chunks", "[]::chunks_exact", "[]::rchunks")
def _in_parts(asked: Asked) -> Any:
    coll, size = asked.coll(), asked.args[1]
    asked.way.need(size > 0)
    left = coll.len if asked.call.name != "windows" or asked.choose(size <= coll.len) else 0
    each = {"len": size} | prefixed(coll.each, "each")
    return Iter(asked.up_to(left), each)


def item_type(asked: Asked, at: int = 0) -> Type | None:
    return iterators.item(asked.memory.program, asked.type(at))


@known("RangeInclusive::new")
def _inclusive(asked: Asked) -> Any:
    return Made("", {("", 0): asked.args[0], ("", 1): asked.args[1]})


@known(
    "RangeInclusive::contains",
    "ops::Range::contains",
    "RangeInclusive::start",
    "RangeInclusive::end",
)
def _in_range(asked: Asked) -> Any:
    return asked.any()


@known("iter::once", "iter::empty")
def _once(asked: Asked) -> Any:
    if not asked.args:
        return ready(asked, Iter(0))
    return ready(asked, Iter(1, asked.memory.sizes(asked.types[0], asked.args[0])))


@known("ExactSizeIterator::len", "Iterator::size_hint")
def _left(asked: Asked) -> Any:
    made = iterator(asked)
    return made.left if asked.to.name == "usize" and made.pace is Pace.EACH else asked.any()
