"""What it takes to do something with all of a value: to drop, copy, compare or show it."""

from __future__ import annotations

from collections.abc import Callable
from enum import Enum
from typing import TYPE_CHECKING, Any

import iterators
from calls import Call
from kinds import ANY_ITERATOR, Type
from library.amounts import amount, size_of
from structure import BITS, COLLECTIONS, TEXTS, behind, length
from values import Code, Most, Number, Unsupported, prefixed, under

if TYPE_CHECKING:
    from walk import Way


class Deed(Enum):
    """What is done, with the trait and the function by which a type does it."""

    DROP = ("Drop", "drop")
    CLONE = ("Clone", "clone")
    COMPARE = ("PartialEq", "eq")
    ORDER = ("Ord", "cmp")
    PARTLY_ORDER = ("PartialOrd", "partial_cmp")
    HASH = ("Hash", "hash")
    SHOW = ("Display", "fmt")
    DEBUG = ("Debug", "fmt")


PLAIN = {
    *BITS,
    "f64",
    "f32",
    "bool",
    "char",
    "!",
    "Ordering",
    "fmt::Error",
    "Infallible",
    "ParseIntError",
}
PLAIN |= {
    "ParseFloatError",
    "TryFromIntError",
    "Layout",
    "ops::Range",
    "RangeInclusive",
    "Argument",
}
PLAIN |= {"Arguments", "*", "PhantomData", "Formatter", "Duration", "Instant"}
BORROWED = {"slice::Iter", "slice::IterMut", "btree_map::Iter", "btree_set::Iter", "Chars", "Bytes"}
BORROWED |= {
    "btree_map::Keys",
    "btree_map::Values",
    "CharIndices",
    "option::Iter",
    "hash_map::Iter",
}
PARTS = {"()", "Option", "Result", "ControlFlow"}


def drop(way: Way, type_: Type, value: Any) -> None:
    if not isinstance(value, Code):
        way.spend(cost(way, Deed.DROP, type_, way.memory.sizes(type_, value)))


def cost(way: Way, deed: Deed, type_: Type, sizes: Most) -> Number:
    """How many steps it takes, for something of such sizes at most."""
    is_lent = type_.name in ("&", "&mut") and deed in (Deed.DROP, Deed.CLONE)
    type_ = behind(type_)
    if is_lent or type_.name in PLAIN or type_.name.startswith("fn "):
        return 0
    if type_.name in TEXTS:
        return 0 if deed is Deed.DROP else size_of(sizes, "len")
    return _way(way, type_)(way, deed, type_, sizes)


def _way(way: Way, type_: Type) -> Callable[[Way, Deed, Type, Most], Number]:
    """How that is found out for what is made of more than one thing."""
    if type_.name in COLLECTIONS:
        return _each
    if type_.name in PARTS or type_.is_closure:
        return _parts
    return _own if way.memory.program.is_own(type_) else _iterator


# The longest texts of values that have no size: 2^128, and the least number above 0 with 17 digits.
LONGEST = dict.fromkeys(BITS, 40) | {"char": 4, "bool": 5, "f64": 350, "f32": 80}


def longest(type_: Type, sizes: Most) -> Number | None:
    """How many bytes a value takes at most when it is shown, if that is known."""
    return sizes.get("len") if type_.name in TEXTS else LONGEST.get(type_.name)


def _each(way: Way, deed: Deed, type_: Type, sizes: Most) -> Number:
    """A step for each element, and what each takes."""
    element = way.memory.program.element(type_)
    each = cost(way, deed, element, under(sizes, "each"))
    if deed is Deed.DROP and is_free(way, element) and type_.name in ("Vec", "[]", "VecDeque"):
        return 0
    static = length(type_)
    return (size_of(sizes, "len") if static is None else static) * (1 + each)


def is_free(way: Way, type_: Type, within: tuple[Type, ...] = ()) -> bool:
    """Whether nothing is to be done to drop something of this type."""
    if type_.name in PLAIN | BORROWED | {"&", "&mut"} or type_.name.startswith("fn "):
        return True
    if type_.name not in PARTS and not way.memory.program.is_own(type_) and not type_.is_closure:
        return False
    if type_ in within or _drops(way, type_):
        return False
    fields = way.memory.program.fields(type_).values()
    return all(is_free(way, it, (*within, type_)) for it in fields)


def _drops(way: Way, type_: Type) -> bool:
    return way.memory.program.own(Call("drop", type_, "Drop"), None) is not None


def _parts(way: Way, deed: Deed, type_: Type, sizes: Most) -> Number:
    program = way.memory.program
    total: Number = 0
    for at, of in program.fields(type_).items():
        total = total + cost(way, deed, of, under(sizes, program.called(type_, at)))
    return total


def _own(way: Way, deed: Deed, type_: Type, sizes: Most) -> Number:
    if deed is Deed.DROP:
        if _drops(way, type_):
            raise Unsupported(f"how `{type_}` is dropped")
        if type_ in _holding(way, type_):
            raise Unsupported(f"how deep a `{type_}` is")
        return _parts(way, deed, type_, sizes)
    trait, name = deed.value
    function = way.memory.program.own(Call(name, type_, trait), None)
    if function is None:
        raise Unsupported(f"`{name}` of `{type_}`")
    given = prefixed(sizes, "_1")
    if deed not in (Deed.CLONE, Deed.SHOW, Deed.DEBUG, Deed.HASH):
        given |= prefixed(sizes, "_2")
    return 1 + amount(way, function, given)


def _holding(way: Way, type_: Type) -> set[Type]:
    """All types that one holds, itself if it can hold another of its kind."""
    program, found = way.memory.program, set()
    left = list(program.fields(type_).values())
    while left:
        for it in left.pop().within():
            if it not in found:
                found.add(it)
                left += program.fields(it).values()
    return found


def _iterator(way: Way, deed: Deed, type_: Type, sizes: Most) -> Number:
    if type_.name == ANY_ITERATOR and deed in (Deed.DROP, Deed.CLONE):
        return size_of(sizes, "left") * (1 + cost(way, deed, type_.args[0], under(sizes, "each")))
    if deed is Deed.DROP and "left" in sizes and is_alike(way, type_):
        item = iterators.item(way.memory.program, type_)
        is_light = all(is_free(way, it) for of in _owning(type_) for it in of.args)
        return 0 if is_light else sizes["left"] * (1 + cost(way, deed, item, under(sizes, "each")))
    if deed is Deed.CLONE and "left" in sizes and not _owning(type_):
        return 0
    raise Unsupported(f"to {deed.name.lower()} a `{type_}`")


def _owning(type_: Type) -> list[Type]:
    """The iterators in it that hold what they give."""
    return [it for it in type_.within() if it.name.endswith("IntoIter")]


def is_alike(way: Way, type_: Type) -> bool:
    """Whether all that an iterator still holds is as light as what it gives."""
    item = iterators.item(way.memory.program, type_)
    held = [it for of in _owning(type_) for it in of.args]
    return all(it == item or is_free(way, it) for it in held)
