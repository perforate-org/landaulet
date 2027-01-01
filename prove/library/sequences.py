"""What has a length: vectors, slices, sets and maps."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from kinds import Type
from library.asked import NONE, Asked, known, names_of
from library.closures import work
from library.costs import Deed, cost
from library.maps import MAPS, SETS
from library.ordering import against
from structure import behind
from values import Coll, Number, Unsupported, prefixed, under
from world import MOST

LISTS = ("Vec", "VecDeque", "[]", "slice", "String", "str", "BinaryHeap")


@known(*names_of("new with_capacity default", *LISTS, *MAPS, *SETS))
def _new(asked: Asked) -> Coll:
    return asked.memory.empty(behind(asked.to))


@known(*names_of("len", *LISTS, *MAPS, *SETS))
def _len(asked: Asked) -> Number:
    return asked.coll().len


@known(*names_of("is_empty", *LISTS, *MAPS, *SETS))
def _is_empty(asked: Asked) -> Any:
    return asked.coll().len == 0


@known(*names_of("capacity", *LISTS))
def _capacity(asked: Asked) -> Any:
    return asked.any()


@known(*names_of("reserve shrink_to_fit", *LISTS))
def _nothing(asked: Asked) -> Any:
    return ()


@known(*names_of("push push_back push_front", "Vec", "VecDeque"))
def _pushed(asked: Asked) -> Any:
    coll, value = asked.coll(), asked.args[1]
    asked.way.need(coll.len < MOST)
    each = asked.memory.most([coll.each, asked.memory.measured(asked.element(), value)])
    items = None
    if coll.items is not None and isinstance(value, int):
        front = asked.call.name == "push_front"
        items = [value, *coll.items] if front else [*coll.items, value]
    asked.put(Coll(coll.len + 1, each, items))
    return ()


@known(*names_of("pop pop_back pop_front", "Vec", "VecDeque"))
def _popped(asked: Asked) -> Any:
    coll = asked.coll()
    if not asked.choose(coll.len > 0):
        return NONE
    front = asked.call.name == "pop_front"
    last = asked.memory.load(coll, 0 if front else coll.len - 1, asked.element())
    items = coll.items and (coll.items[1:] if front else coll.items[:-1])
    asked.put(replace(coll, len=coll.len - 1, items=items))
    return asked.some(last)


@known(*names_of("clear", *LISTS, *MAPS, *SETS))
def _cleared(asked: Asked) -> Any:
    _drop_all(asked)
    asked.put(asked.memory.empty(asked.type()))
    return ()


def _drop_all(asked: Asked) -> None:
    asked.way.spend(cost(asked.way, Deed.DROP, asked.type(), asked.sizes()))


@known(*names_of("truncate", "Vec", "String", "VecDeque"))
def _truncated(asked: Asked) -> Any:
    _drop_all(asked)
    coll, len_ = asked.coll(), asked.args[1]
    if asked.choose(len_ < coll.len):
        asked.put(replace(coll, len=len_, items=coll.items and coll.items[:len_]))
    return ()


@known(*names_of("insert", "Vec", "VecDeque"))
def _inserted(asked: Asked) -> Any:
    coll = asked.coll()
    asked.way.need(asked.args[1] <= coll.len)
    asked.way.spend(coll.len)
    each = asked.memory.most([coll.each, asked.memory.measured(asked.element(), asked.args[2])])
    asked.put(Coll(coll.len + 1, each))
    return ()


@known(*names_of("remove swap_remove", "Vec"))
def _removed(asked: Asked) -> Any:
    coll, at = asked.coll(), asked.args[1]
    asked.way.need(at < coll.len)
    if asked.call.name == "remove":
        asked.way.spend(coll.len)
    value = asked.memory.load(coll, at, asked.element())
    asked.put(replace(coll, len=coll.len - 1, items=None))
    return value


@known(*names_of("append extend_from_slice", "Vec", "VecDeque"))
def _appended(asked: Asked) -> Any:
    coll, other = asked.coll(), asked.coll(1)
    if asked.call.name == "append":
        asked.way.spend(other.len)
        asked.put(asked.memory.empty(asked.type(1)), 1)
    else:
        asked.way.spend(cost(asked.way, Deed.CLONE, asked.type(), asked.sizes(1)))
    asked.put(Coll(coll.len + other.len, asked.memory.most([coll.each, other.each])))
    return ()


@known("slice::from_ref")
def _of_one(asked: Asked) -> Coll:
    return Coll(1, asked.memory.measured(asked.types[0], asked.args[0]))


@known("vec::from_elem")
def _repeated(asked: Asked) -> Any:
    value, count = asked.args
    of = asked.types[0]
    each = asked.memory.measured(of, value)
    asked.way.spend(count * (1 + cost(asked.way, Deed.CLONE, of, each)))
    items = [value] * count if isinstance(value, int) and isinstance(count, int) else None
    return Coll(count, each, items)


@known(*names_of("swap", "[]", "Vec"))
def _swapped(asked: Asked) -> Any:
    coll, a, b = asked.coll(), *asked.args[1:]
    asked.way.need(a < coll.len)
    asked.way.need(b < coll.len)
    first, second = (asked.memory.load(coll, it, asked.element()) for it in (a, b))
    for at, value in ((a, second), (b, first)):
        if coll.items is not None:
            coll.items[coll.start + at] = value
    return ()


@known(*names_of("reverse rotate_left rotate_right", "[]", "Vec"))
def _reversed(asked: Asked) -> Any:
    coll = asked.coll()
    asked.way.spend(coll.len)
    asked.put(replace(coll, items=None))
    return ()


@known(*names_of("fill", "[]"))
def _filled(asked: Asked) -> Any:
    coll = asked.coll()
    each = asked.memory.measured(asked.element(), asked.args[1])
    asked.way.spend(coll.len * (1 + cost(asked.way, Deed.CLONE, asked.element(), each)))
    asked.put(Coll(coll.len, each))
    return ()


@known(*names_of("copy_from_slice clone_from_slice", "[]"))
def _overwritten(asked: Asked) -> Any:
    coll, other = asked.coll(), asked.coll(1)
    asked.way.need(coll.len == other.len)
    asked.way.spend(cost(asked.way, Deed.CLONE, Type("Vec", asked.type().args[:1]), asked.sizes(1)))
    asked.put(Coll(coll.len, other.each))
    return ()


@known(*names_of("contains", "[]", "Vec", "VecDeque"))
def _contains(asked: Asked) -> Any:
    each = against(asked, asked.element(), under(asked.sizes(), "each"), 1)
    asked.way.spend(asked.coll().len * (1 + cost(asked.way, Deed.COMPARE, asked.element(), each)))
    return asked.any()


@known(*names_of("retain", "Vec", "BTreeMap", "BTreeSet", "HashMap", "HashSet"))
def _retained(asked: Asked) -> Any:
    coll = asked.coll()
    each = under(asked.sizes(), "each")
    is_map = asked.type().name in MAPS
    taken, _ = work(asked, 1, [under(each, "0"), under(each, "1")] if is_map else [each])
    asked.way.spend(coll.len * (1 + taken))
    _drop_all(asked)
    _fewer(asked, coll)
    return ()


def _fewer(asked: Asked, coll: Coll) -> None:
    asked.put(Coll(asked.up_to(coll.len), coll.each))


@known(*names_of("dedup dedup_by dedup_by_key", "Vec"))
def _deduped(asked: Asked) -> Any:
    coll, each = asked.coll(), under(asked.sizes(), "each")
    if asked.call.name == "dedup":
        taken = cost(asked.way, Deed.COMPARE, asked.element(), each)
    else:
        raise Unsupported(f"a call of `{asked.call}`")
    asked.way.spend(coll.len * (1 + taken))
    _drop_all(asked)
    _fewer(asked, coll)
    return ()


@known(*names_of("concat join", "[]", "slice"))
def _joined(asked: Asked) -> Any:
    coll = asked.coll()
    element = behind(asked.element())
    longest = coll.each.get("len")
    if longest is None:
        raise Unsupported(f"the lengths of each `{element}`")
    between = asked.held(1).len if len(asked.args) > 1 and isinstance(asked.held(1), Coll) else 1
    most = coll.len * (longest + between)
    asked.way.spend(most)
    return asked.within({"len": most} | prefixed(under(coll.each, "each"), "each"))
