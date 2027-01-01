"""What is put around an iterator."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

import iterators
from frames import after
from kinds import Type
from library.asked import Asked, known
from library.closures import work
from library.costs import Deed, cost
from library.turns import item_type, iter_of, ready
from places import Part
from structure import behind, length
from values import Iter, Most, Number, Pace, Unsupported, prefixed, under


def _adapt(*names: str) -> Any:
    return known(*(f"Iterator::{it}" for it in names))


@_adapt("map", "filter_map", "map_while", "inspect", "filter", "take_while", "skip_while")
def _mapped(asked: Asked) -> Any:
    made, name = iter_of(asked), asked.call.name
    taken, returned = work(asked, 1, [made.each])
    due = made.owed + made.left * taken
    _spoil_lent(asked, made)
    if name in ("filter", "take_while", "skip_while", "inspect"):
        pace = made.pace if name == "inspect" else Pace.SOME
        return ready(asked, replace(made, due=due, pace=pace))
    each = returned if name == "map" else under(returned, "Some.0")
    pace = made.pace if name == "map" else Pace.SOME
    return ready(asked, Iter(made.left, each, due, pace))


def _spoil_lent(asked: Asked, made: Iter) -> None:
    for _, ref in made.borrows:
        asked.memory.write(ref, after(asked.memory, ref))


@_adapt("flat_map", "flatten")
def _flat(asked: Asked) -> Any:
    made = iter_of(asked)
    if asked.call.name == "flatten":
        taken, returned = 0, dict(made.each)
        of = item_type(asked)
    else:
        taken, returned = work(asked, 1, [made.each])
        code = asked.memory.program.function_of(behind(asked.types[1]))
        of = code.returns if code else None
    if of is None or made.borrows:
        raise Unsupported("what each item of an iterator gives")
    of = behind(of)
    count, each, due = _inner(asked, of, asked.memory.filled(of, returned) | returned)
    whole = made.owed + made.left * (1 + taken + due)
    return ready(asked, Iter(made.left * count, each, whole, Pace.SOME))


def _inner(asked: Asked, of: Type, sizes: Most) -> tuple[Number, Most, Number]:
    """How many items something of these sizes gives at most, what they hold, and what that takes."""
    if of.name in ("Option", "Result"):
        return 1, under(sizes, "Some.0" if of.name == "Option" else "Ok.0"), 0
    static = length(of)
    if static is not None:
        return static, under(sizes, "each"), 0
    name = "len" if "len" in sizes else "left"
    if name not in sizes:
        raise Unsupported(f"how many items a `{of}` gives")
    return sizes[name], under(sizes, "each"), sizes.get("due", 0)


@_adapt("enumerate")
def _numbered(asked: Asked) -> Any:
    made = iter_of(asked)
    item_ = iterators.item(asked.memory.program, asked.to)
    inner_ = item_.args[1] if item_ else Type("()")
    part = Part(("", 1), inner_)
    borrows = tuple(((part, *path), ref) for path, ref in made.borrows)
    each = {"0": made.left} | prefixed(made.each, "1")
    return ready(asked, replace(made, each=each, of=None, borrows=borrows))


@_adapt("zip")
def _zipped(asked: Asked) -> Any:
    both = [iter_of(asked, at) for at in (0, 1)]
    item_ = iterators.item(asked.memory.program, asked.to)
    types = item_.args if item_ else (Type("()"), Type("()"))
    borrows = tuple(
        ((Part(("", at), types[at]), *path), ref)
        for at, it in enumerate(both)
        for path, ref in it.borrows
    )
    each = prefixed(both[0].each, "0") | prefixed(both[1].each, "1")
    due = _sum_of(it.due for it in both)
    some = [it for it in both if it.pace is Pace.SOME]
    passed = sum((it.left for it in some), 0)
    due = due + passed if due is not None and some else due
    pace = Pace.SOME if some else Pace.EACH
    left = asked.memory.world.smaller(both[0].left, both[1].left)
    return ready(asked, Iter(left, each, due, pace, None, borrows))


def _sum_of(dues: Any) -> Number | None:
    known_ = [it for it in dues if it is not None]
    return sum(known_[1:], known_[0]) if known_ else None


@_adapt("chain")
def _chained(asked: Asked) -> Any:
    both = [iter_of(asked, at) for at in (0, 1)]
    if any(it.borrows for it in both):
        raise Unsupported("a chain of what may be written to")
    each = asked.memory.most([both[0].each, both[1].each])
    empty = [it for it in both if isinstance(it.left, int) and it.left == 0]
    each = both[1 - both.index(empty[0])].each if empty else each
    pace = Pace.SOME if any(it.pace is Pace.SOME for it in both) else Pace.EACH
    due = _sum_of(it.due for it in both)
    return ready(asked, Iter(both[0].left + both[1].left, each, due, pace))


@_adapt("rev", "fuse", "by_ref", "peekable", "copied", "cloned")
def _same(asked: Asked) -> Any:
    name = asked.call.name
    if name == "by_ref":
        return asked.args[0]
    made = iter_of(asked)
    if name == "cloned":
        of = item_type(asked)
        taken = cost(asked.way, Deed.CLONE, behind(of), made.each) if of else None
        if taken is None:
            raise Unsupported("what each item of an iterator takes to copy")
        is_free = isinstance(taken, int) and taken == 0
        due = made.due if is_free else made.owed + made.left * taken
        return ready(asked, replace(made, due=due))
    return ready(asked, replace(made, of=made.of if name != "rev" else None))


@_adapt("take", "skip", "step_by")
def _fewer(asked: Asked) -> Any:
    made, count = iter_of(asked), asked.args[1]
    if asked.call.name == "take":
        left = asked.memory.world.smaller(made.left, count)
        if made.pace is Pace.SOME:
            left = made.left
        return ready(asked, replace(made, left=left, of=None))
    if asked.call.name == "step_by":
        asked.way.need(count > 0)
        return ready(asked, replace(made, pace=Pace.SOME, of=None))
    left = made.left - count if asked.choose(made.left >= count) else 0
    if made.pace is Pace.SOME or not asked.memory.program.is_slice(asked.type()):
        # It goes over what it skips.
        return ready(asked, replace(made, pace=Pace.SOME, of=None))
    return ready(asked, replace(made, left=left, of=None))
