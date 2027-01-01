"""Comparisons, and what goes by them: searching and sorting."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from arithmetic import COMPARE, is_number, is_truth
from kinds import Type
from library.asked import Asked, known
from library.closures import work
from library.costs import Deed, cost
from proved import Proved
from structure import behind
from terms import Of, Term
from values import Most, Number, Ref, under

# What is known of those, as of functions: ``of`` is how many elements there are, ``by`` what one
# comparison takes.
_LOG = Term(("by",), Of.BITS.value, ("of",))
_TIMES = Term(("by", "of"), Of.BITS.value, ("of",))
SEARCH, SORT = "a search", "a sort"
LOGARITHMIC = {
    SEARCH: Proved({_LOG: 1, Term(("by",)): 1}, None, []),
    SORT: Proved({_TIMES: 1, Term(("by", "of")): 1}, None, []),
}

SIGNS = {"lt": "Lt", "le": "Le", "gt": "Gt", "ge": "Ge", "eq": "Eq", "ne": "Ne"}


@known(*(f"{of}::{it}" for of in ("PartialEq", "PartialOrd") for it in SIGNS))
def _compared(asked: Asked) -> Any:
    a, b = asked.held(0), asked.held(1)
    if all(map(is_number, (a, b))) or all(map(is_truth, (a, b))):
        return COMPARE[SIGNS[asked.call.name]](a, b)
    equal = asked.call.trait == "PartialEq"
    asked.way.spend(smaller_cost(asked, Deed.COMPARE if equal else Deed.PARTLY_ORDER))
    return asked.any()


def smaller_cost(asked: Asked, deed: Deed) -> Number:
    """What it takes to compare two. What ends first ends it, but which one that is, is not said."""
    return cost(asked.way, deed, asked.type(0), against(asked, asked.type(0), asked.sizes(0), 1))


def against(asked: Asked, type_: Type, sizes: Most, at: int) -> Most:
    """The sizes for which something of this type is compared with an argument.

    What a type of the program does may go over all of either.
    """
    if not any(map(asked.memory.program.is_own, type_.within())):
        return sizes
    return asked.memory.most([sizes, asked.sizes(at)])


@known("Ord::cmp", "PartialOrd::partial_cmp")
def _ordered(asked: Asked) -> Any:
    deed = Deed.ORDER if asked.call.name == "cmp" else Deed.PARTLY_ORDER
    asked.way.spend(smaller_cost(asked, deed))
    return asked.any()


@known("Ord::max", "Ord::min", "cmp::max", "cmp::min")
def _extreme(asked: Asked) -> Any:
    a, b = asked.args
    if not (is_number(a) and is_number(b)):
        asked.way.spend(smaller_cost(asked, Deed.ORDER))
        most = asked.memory.most([asked.sizes(0), asked.sizes(1)])
        return asked.within(most)
    first = asked.choose(a >= b) == (asked.call.name == "max")
    return a if first else b


@known("Ord::clamp")
def _clamped(asked: Asked) -> Any:
    value, least, most = asked.args
    if not is_number(value):
        return asked.any()
    asked.way.need(least <= most)
    if asked.choose(value < least):
        return least
    return value if asked.choose(value <= most) else most


@known("Ordering::*")
def _ordering(asked: Asked) -> Any:
    if asked.call.name == "then_with":
        taken, _ = work(asked, 1, [])
        asked.way.spend(taken)
    return asked.any()


@known("Hash::hash", "Hasher::finish")
def _hashed(asked: Asked) -> Any:
    asked.way.spend(cost(asked.way, Deed.HASH, asked.type(), asked.sizes()))
    return asked.any()


def search(asked: Asked, count: Number, by: Number) -> None:
    """Counts a search among so many, of which each comparison takes so long."""
    _count(asked, SEARCH, count, by)


def sort(asked: Asked, count: Number, by: Number) -> None:
    _count(asked, SORT, count, by)


def _count(asked: Asked, name: str, count: Number, by: Number) -> None:
    asked.memory.program.proved.setdefault(name, LOGARITHMIC[name])
    asked.way.calls.append((name, {"of": count, "by": by + 1}))


def key_cost(asked: Asked, map_: Type, sizes: Most) -> Number:
    """What it takes to compare two keys of a map or a set of these sizes."""
    element = asked.memory.program.element(map_)
    is_map = map_.name.endswith("Map")
    key = element.args[0] if is_map else element
    of = under(sizes, "each.0" if is_map else "each")
    deed = Deed.HASH if map_.name.startswith("Hash") else Deed.ORDER
    return cost(asked.way, deed, key, of)


@known(
    "[]::sort",
    "[]::sort_unstable",
    "slice::sort",
    "slice::sort_unstable",
    "BinaryHeap::into_sorted_vec",
)
def _sorted(asked: Asked) -> Any:
    by = cost(asked.way, Deed.ORDER, asked.element(), under(asked.sizes(), "each"))
    coll = asked.coll()
    if coll.items is not None:
        end = coll.start + coll.len
        coll.items[coll.start : end] = sorted(coll.items[coll.start : end])
    sort(asked, coll.len, by)
    return ()


NAMES = [f"{of}::{it}" for of in ("[]", "slice") for it in ("sort_by", "sort_unstable_by")]
KEYS = [f"{it}_key" for it in NAMES] + ["slice::sort_by_cached_key", "[]::sort_by_cached_key"]


@known(*NAMES)
def _sorted_by(asked: Asked) -> Any:
    each = under(asked.sizes(), "each")
    by, _ = work(asked, 1, [each, each])
    return _put_in_some_order(asked, by)


@known(*KEYS)
def _sorted_by_key(asked: Asked) -> Any:
    each = under(asked.sizes(), "each")
    by, made = work(asked, 1, [each])
    key = asked.memory.program.function_of(behind(asked.types[1]))
    compared = cost(asked.way, Deed.ORDER, key.returns, made) if key else 0
    return _put_in_some_order(asked, 2 * by + compared)


def _put_in_some_order(asked: Asked, by: Number) -> Any:
    coll = asked.coll()
    sort(asked, coll.len, by)
    if isinstance(asked.args[0], Ref):
        asked.put(replace(coll, items=None))
    return ()


@known("[]::partition_point", "[]::binary_search_by", "[]::binary_search_by_key")
def _searched(asked: Asked) -> Any:
    by, _ = work(asked, len(asked.args) - 1, [under(asked.sizes(), "each")])
    return _found(asked, by)


@known("[]::binary_search")
def _searched_for(asked: Asked) -> Any:
    of = asked.element()
    each = against(asked, of, under(asked.sizes(), "each"), 1)
    return _found(asked, cost(asked.way, Deed.ORDER, of, each))


def _found(asked: Asked, by: Number) -> Any:
    len_ = asked.coll().len
    search(asked, len_, by)
    if asked.to.name == "usize":
        return asked.up_to(len_)
    return asked.within({"Ok.0": len_, "Err.0": len_})
