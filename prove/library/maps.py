"""Sets and maps."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from kinds import Type
from library.asked import NONE, Asked, known, names_of
from library.ordering import key_cost, search
from structure import behind
from values import Coll, Made, Most, Ref, prefixed, under

MAPS = ("BTreeMap", "HashMap")


SETS = ("BTreeSet", "HashSet")


def search_key(asked: Asked) -> None:
    """Counts what it takes to find a key."""
    type_ = asked.type()
    by = key_cost(asked, type_, _with_key(asked))
    if type_.name.startswith("Hash"):
        asked.way.spend(by)
    else:
        search(asked, asked.coll().len, by)


def _with_key(asked: Asked) -> Most:
    """The sizes of a map, with the key asked for among those of its own."""
    sizes, name = asked.sizes(), "each.0" if asked.type().name in MAPS else "each"
    if len(asked.args) < 2:
        return sizes
    key = asked.memory.sizes(asked.type(1), asked.held(1))
    own = under(sizes, name)
    larger = {it: asked.memory.world.larger(own[it], key[it]) for it in own if it in key}
    return sizes | prefixed(larger, name)


@known(*names_of("get get_mut contains_key contains", *MAPS, *SETS))
def _looked_up(asked: Asked) -> Any:
    search_key(asked)
    if asked.to.name == "bool":
        return asked.any()
    if not asked.choose(asked.memory.new(Type("bool"))):
        return NONE
    return asked.some(_value_in(asked))


def _value_in(asked: Asked) -> Any:
    """A value in a map. To write to one may make it larger than any was."""
    type_, coll = asked.type(), asked.coll()
    of = type_.args[-1]
    name = "1" if type_.name in MAPS else ""
    if behind(asked.to).name != "&mut" and not asked.call.name.endswith("mut"):
        return asked.memory.within(of, under(coll.each, name))
    return _written_in(asked, of)


def _written_in(asked: Asked, of: Type) -> Ref:
    coll = asked.coll()
    keys = {it: size for it, size in coll.each.items() if not it.startswith("1")}
    element = asked.memory.program.element(asked.type())
    asked.put(replace(coll, each=asked.memory.filled(element, keys)))
    cell = f"*{asked.memory.world.fresh()}"
    asked.memory.types[cell], asked.memory.values[cell] = of, asked.memory.new(of)
    return Ref(cell)


@known(*names_of("insert", *MAPS, *SETS))
def _put_in(asked: Asked) -> Any:
    search_key(asked)
    coll, given = asked.coll(), asked.args[1:]
    element = asked.memory.program.element(asked.type())
    if asked.type().name in MAPS:
        value: Any = Made("", {("", at): it for at, it in enumerate(given)})
    else:
        value = given[0]
    each = asked.memory.most([coll.each, asked.memory.measured(element, value)])
    is_new = asked.choose(asked.memory.new(Type("bool")))
    asked.put(Coll(coll.len + 1 if is_new else coll.len, each))
    return asked.any() if asked.to.name == "bool" else _old(asked, coll, is_new=is_new)


def _old(asked: Asked, coll: Coll, *, is_new: bool) -> Any:
    if is_new:
        return NONE
    return asked.some(asked.memory.within(asked.type().args[1], under(coll.each, "1")))


@known(*names_of("remove", *MAPS, *SETS), *names_of("pop_first pop_last", "BTreeMap", "BTreeSet"))
def _taken_out(asked: Asked) -> Any:
    search_key(asked)
    coll = asked.coll()
    if not (asked.choose(coll.len > 0) and asked.choose(asked.memory.new(Type("bool")))):
        return False if asked.to.name == "bool" else NONE
    asked.put(replace(coll, len=coll.len - 1))
    if asked.to.name == "bool":
        return True
    is_value = asked.type().name in MAPS and asked.call.name == "remove"
    return asked.within(prefixed(under(coll.each, "1") if is_value else coll.each, "Some.0"))


@known(*names_of("entry", *MAPS))
def _entry(asked: Asked) -> Any:
    """The place of a key. That it may be new is counted at once."""
    search_key(asked)
    coll = asked.coll()
    type_ = asked.type()
    key = asked.memory.measured(type_.args[0], asked.args[1])
    values = asked.memory.filled(type_.args[1], {})
    each = prefixed(asked.memory.most([under(coll.each, "0"), key]), "0") | prefixed(values, "1")
    is_new = asked.choose(asked.memory.new(Type("bool")))
    asked.put(Coll(coll.len + 1 if is_new else coll.len, each))
    return Made("", {("Entry", 0): is_new})


@known("btree_map::Entry::or_insert", "hash_map::Entry::or_insert", "btree_map::Entry::or_default")
def _from_entry(asked: Asked) -> Any:
    of = behind(asked.to).args[0]
    cell = f"*{asked.memory.world.fresh()}"
    asked.memory.types[cell], asked.memory.values[cell] = of, asked.memory.new(of)
    return Ref(cell)
