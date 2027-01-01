"""One step of an iterator."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from kinds import Type
from library.asked import NONE, Asked, iterator, known
from library.turns import ends
from places import Part
from structure import RANGES, behind
from values import At, Iter, Made, Most, Number, Pace, Ref, Unsupported, under


@known("Iterator::next", "DoubleEndedIterator::next_back")
def _next(asked: Asked) -> Any:
    if asked.type().name in RANGES:
        return _next_number(asked)
    made = iterator(asked)
    if made.pace is Pace.EACH and not asked.choose(made.left > 0):
        return _over_now(asked, made)
    if made.pace is Pace.SOME and not asked.choose(asked.memory.new(Type("bool"))):
        return _over_now(asked, made)
    return _some_next(asked, made)


def _over_now(asked: Asked, made: Iter) -> Made:
    """The end, before which it still goes over what it passes."""
    asked.way.spend(rest_of(made))
    asked.put(replace(made, left=0, due=None if made.due is None else 0))
    return NONE


def rest_of(made: Iter) -> Number:
    passed = made.left if made.pace is Pace.SOME else 0
    return passed + made.owed


def _some_next(asked: Asked, made: Iter) -> Any:
    asked.way.need(made.left > 0)
    left = made.left - 1
    if made.pace is Pace.SOME:
        left = asked.up_to(left)
        asked.way.spend(made.left - left)
    due = made.due
    if due is not None:
        due = asked.up_to(due)
        asked.way.spend(made.due - due)
    asked.put(replace(made, left=left, due=due))
    return asked.some(_item(asked, made))


def _item(asked: Asked, made: Iter) -> Any:
    type_ = behind(asked.to).args[0]
    if made.of is not None and asked.call.name == "next":
        return asked.memory.load(made.of, made.of.len - made.left, type_)
    return item(asked, made, type_)


def item(asked: Asked, made: Iter, type_: Type) -> Any:
    """Any item, with the places of its parts that may be written to."""
    refs = {at: ref.then(At(_place(asked, made))) for at, ref in made.borrows}
    if () in refs:
        return refs[()]
    return _with(asked, type_, made.each, refs)


def _place(asked: Asked, made: Iter) -> Number:
    return asked.up_to(made.left)


def _with(asked: Asked, type_: Type, each: Most, refs: dict[tuple[Part, ...], Ref]) -> Any:
    if not refs:
        if asked.memory.program.writes(type_):
            raise Unsupported(f"where a `{type_}` leads")
        return asked.memory.within(type_, each)
    own = {}
    for at, of in asked.memory.program.fields(type_).items():
        within = {path[1:]: ref for path, ref in refs.items() if path[0].at == at}
        name = asked.memory.program.called(type_, at)
        own[at] = within[()] if () in within else _with(asked, of, under(each, name), within)
    return Made("", own)


def _next_number(asked: Asked) -> Any:
    value, type_ = asked.held(), asked.type()
    start, end = ends(asked, value, type_)
    if not asked.choose(start < end):
        return NONE
    if asked.call.name == "next_back":
        last = end - 1
        if type_.name == "RangeInclusive":
            # Below 0 it has no place to go to, and is over.
            asked.put(value.but(("", 1), last - 1 if asked.choose(last > 0) else 0))
            if not asked.choose(last > 0):
                asked.put(value.but(("", 0), 1).but(("", 1), 0))
            return asked.some(last)
        asked.put(value.but(("", 1), last))
        return asked.some(last)
    asked.put(value.but(("", 0), start + 1))
    return asked.some(start)


@known("Peekable::peek")
def _peeked(asked: Asked) -> Any:
    made = iterator(asked)
    if made.due is None and made.pace is Pace.EACH:
        return (
            asked.some(item(asked, made, behind(asked.to).args[0]))
            if asked.choose(made.left > 0)
            else NONE
        )
    raise Unsupported("the next of an iterator that works for it")
