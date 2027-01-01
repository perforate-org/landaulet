"""What the standard library's functions do to sizes.

Each takes a time that depends on no size, or does so on average over many calls, as ``Vec::push``
does. One that takes longer does not belong here, as its steps would not be counted.
"""

from __future__ import annotations

import re
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from values import Element, Iter, Maybe, Range, Slice, Unsupported, Vec

if TYPE_CHECKING:
    from walk import Way

# A slice has no more elements than this if they take room at all.
MOST = 2**63 - 1


def call(way: Way, name: str, args: list[Any]) -> Any:
    for pattern, do in KNOWN:
        if found := pattern.fullmatch(name):
            return do(way, args, *found.groups())
    raise Unsupported(f"a call of `{name}`")


def _into_iter(way: Way, args: list[Any]) -> Any:
    if isinstance(args[0], Range):
        return args[0]
    return Iter(args[0].len, args[0])


def _next_in_range(way: Way, args: list[Any]) -> Maybe:
    at = way.borrowed(args[0])
    if not way.choose(at.start < at.end):
        return Maybe(False)
    way.state[args[0].local] = Range(at.start + 1, at.end)
    return Maybe(True, at.start)


def _next_in_slice(way: Way, args: list[Any], type_: str) -> Maybe:
    at = way.borrowed(args[0])
    if not way.choose(at.left > 0):
        return Maybe(False)
    way.state[args[0].local] = Iter(at.left - 1, at.of)
    of = at.of or Slice(at.left)
    return Maybe(True, Element(way.world.load(way, of, of.len - at.left, type_)))


def _wrapping(way: Way, args: list[Any], type_: str, sign: str) -> Any:
    if all(isinstance(it, int) for it in args):
        return way.compute(sign.title(), *args, type_)
    # Such numbers are seldom sizes, and to tell where they wrap makes many ways of one.
    return way.world.any(way, type_)


def _len(way: Way, args: list[Any]) -> Any:
    return way.borrowed(args[0]).len


def _is_empty(way: Way, args: list[Any]) -> Any:
    return _len(way, args) == 0


def _swap(way: Way, args: list[Any], type_: str) -> tuple[()]:
    slice_, a, b = args
    way.need(a < slice_.len)
    way.need(b < slice_.len)
    first, second = (way.world.load(way, slice_, it, type_) for it in (a, b))
    way.world.store(slice_, a, second)
    way.world.store(slice_, b, first)
    return ()


def _new(way: Way, args: list[Any]) -> Vec:
    return Vec(0, ())


def _push(way: Way, args: list[Any]) -> tuple[()]:
    vec = way.borrowed(args[0])
    way.need(vec.len < MOST)
    items = None if vec.items is None else (*vec.items, args[1])
    way.state[args[0].local] = Vec(vec.len + 1, items)
    return ()


def _pop(way: Way, args: list[Any], type_: str) -> Maybe:
    vec = way.borrowed(args[0])
    if not way.choose(vec.len > 0):
        return Maybe(False)
    last = _held(way, vec, vec.len - 1, type_)
    way.state[args[0].local] = Vec(vec.len - 1, vec.items[:-1] if vec.items else None)
    return Maybe(True, last)


def _index_vec(way: Way, args: list[Any], type_: str) -> Element:
    vec = way.borrowed(args[0])
    way.need(args[1] < vec.len)
    return Element(_held(way, vec, args[1], type_))


def _held(way: Way, vec: Vec, at: Any, type_: str) -> Any:
    return vec.items[at] if vec.items and isinstance(at, int) else way.world.any(way, type_)


def _part(way: Way, args: list[Any]) -> Slice:
    slice_, range_ = args
    start = 0 if range_.start is None else range_.start
    end = slice_.len if range_.end is None else range_.end
    way.need(start <= end)
    way.need(end <= slice_.len)
    within = slice_.start + start if slice_.items is not None else 0
    return Slice(end - start, slice_.items, within)


RANGE = r"(?:std::ops::)?Range"

KNOWN: list[tuple[re.Pattern[str], Callable[..., Any]]] = [
    (re.compile(pattern), do)
    for pattern, do in [
        (rf"<{RANGE}<usize> as IntoIterator>::into_iter", _into_iter),
        (r"<&(?:mut )?\[\w+\] as IntoIterator>::into_iter", _into_iter),
        (rf"<{RANGE}<usize> as Iterator>::next", _next_in_range),
        (r"<std::slice::Iter<'_, (\w+)> as Iterator>::next", _next_in_slice),
        (r"core::num::<impl (u\d+|usize)>::wrapping_(add|sub|mul)", _wrapping),
        (r"(?:core::slice::<impl \[\w+\]>|Vec::<\w+>)::is_empty", _is_empty),
        (r"(?:core::slice::<impl \[\w+\]>|Vec::<\w+>)::len", _len),
        (r"core::slice::<impl \[(\w+)\]>::swap", _swap),
        (r"Vec::<\w+>::new", _new),
        (r"Vec::<\w+>::push", _push),
        (r"Vec::<(\w+)>::pop", _pop),
        (r"<Vec<(\w+)> as Index<usize>>::index", _index_vec),
        (rf"<\[\w+\] as Index(?:Mut)?<{RANGE}(?:To|From)?<usize>>>::index(?:_mut)?", _part),
    ]
]
