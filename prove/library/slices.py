"""Elements and parts of slices and vectors."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from kinds import Type
from library.asked import NONE, Asked, known, names_of
from library.maps import MAPS, search_key
from places import Part
from values import At, Coll, Made, Number, Ref, Unsupported, under


@known(*names_of("first last get get_unchecked", "[]", "Vec"), *names_of("first last", "BTreeSet"))
def _got(asked: Asked) -> Any:
    """One element, or a part of a slice."""
    return _at(asked) if len(asked.args) < 2 or not _is_range(asked) else _some_part(asked)


@known(*names_of("first_mut last_mut get_mut", "[]", "Vec"))
def _got_to_write(asked: Asked) -> Any:
    if len(asked.args) > 1 and _is_range(asked):
        raise Unsupported("a part of a slice to write to")
    return _at(asked, writes=True)


def _at(asked: Asked, *, writes: bool = False) -> Any:
    coll = asked.coll()
    name = asked.call.name.removesuffix("_mut")
    at = {"first": 0, "last": coll.len - 1}.get(name)
    at = asked.args[1] if at is None else at
    if not asked.choose(at < coll.len if name == "get" else coll.len > 0):
        return NONE
    if writes:
        return asked.some(asked.args[0].then(At(at)))
    return asked.some(asked.memory.load(coll, at, asked.element()))


def _is_range(asked: Asked) -> bool:
    return asked.type(1).name.startswith(("Range", "ops::Range"))


def _ends(asked: Asked, coll: Coll) -> tuple[Number, Number]:
    """From where to where a range goes."""
    range_, type_ = asked.held(1), asked.type(1)
    fields = asked.memory.program.fields(type_)
    ends: dict[str, Number] = {
        asked.memory.program.called(type_, at): asked.memory.part(range_, type_, Part(at, of))
        for at, of in fields.items()
    }
    end = ends.get("end", coll.len)
    return ends.get("start", 0), end + 1 if "Inclusive" in type_.name else end


def _some_part(asked: Asked) -> Any:
    coll = asked.coll()
    start, end = _ends(asked, coll)
    if asked.choose(start <= end) and asked.choose(end <= coll.len):
        return asked.some(_part(coll, start, end))
    return NONE


def _part(coll: Coll, start: Number, end: Number) -> Coll:
    if isinstance(start, int):
        return replace(coll, len=end - start, start=coll.start + start)
    return Coll(end - start, coll.each)


@known("Index::index", "IndexMut::index_mut")
def _indexed(asked: Asked) -> Any:
    coll = asked.coll()
    if asked.type().name in MAPS:
        search_key(asked)
        return asked.memory.within(asked.type().args[1], under(coll.each, "1"))
    writes = asked.call.name == "index_mut"
    if not _is_range(asked):
        asked.way.need(asked.args[1] < coll.len)
        if writes:
            return asked.args[0].then(At(asked.args[1]))
        return asked.memory.load(coll, asked.args[1], asked.element())
    start, end = _ends(asked, coll)
    asked.way.need(start <= end)
    asked.way.need(end <= coll.len)
    return _lent(asked, 0, _part(coll, start, end)) if writes else _part(coll, start, end)


def _lent(asked: Asked, at: int, part: Coll) -> Ref:
    """A part of a slice as a cell by itself. What is written to it changes what the whole holds."""
    memory = asked.memory
    if memory.program.lengths(asked.element(at)):
        whole = asked.coll(at)
        asked.put(replace(whole, each=memory.filled(asked.element(at), {})), at)
        part = replace(part, each=memory.filled(asked.element(at), {}))
    cell = f"*{memory.world.fresh()}"
    memory.types[cell] = Type("[]", asked.type(at).args[:1])
    memory.values[cell] = part
    return Ref(cell)


@known(*names_of("split_at split_at_mut", "[]"))
def _split(asked: Asked) -> Any:
    coll, at = asked.coll(), asked.args[1]
    asked.way.need(at <= coll.len)
    parts: list[Any] = [_part(coll, 0, at), _part(coll, at, coll.len)]
    if asked.call.name.endswith("mut"):
        parts = [_lent(asked, 0, it) for it in parts]
    return Made("", {("", place): it for place, it in enumerate(parts)})


@known(*names_of("split_first split_last", "[]"))
def _without_one(asked: Asked) -> Any:
    coll, first = asked.coll(), asked.call.name.endswith("first")
    if not asked.choose(coll.len > 0):
        return NONE
    one = asked.memory.load(coll, 0 if first else coll.len - 1, asked.element())
    rest = _part(coll, 1, coll.len) if first else _part(coll, 0, coll.len - 1)
    return asked.some(Made("", {("", 0): one, ("", 1): rest}))
