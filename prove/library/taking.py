"""What goes over an iterator to its end, or may stop before."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from calls import Call
from frames import after
from kinds import Type
from library.asked import NONE, Asked, known, names_of
from library.closures import work
from library.costs import Deed, cost, is_alike
from library.ordering import key_cost, sort
from library.turns import item_type, iter_of
from structure import behind
from values import Coll, Iter, Made, Number, Pace, Ref, Unsupported, prefixed, under


def go_over(asked: Asked, made: Iter, each: Number = 0, at: int = 0) -> None:
    """Counts a step for each that is left, and what is done with each."""
    asked.way.spend(made.left * (1 + each) + made.owed)
    for _, ref in made.borrows:
        asked.memory.write(ref, after(asked.memory, ref))
    if isinstance(asked.args[at], Ref) and isinstance(asked.held(at), Iter):
        due = None if made.due is None else asked.up_to(made.due)
        asked.put(replace(made, left=asked.up_to(made.left), due=due), at)


@known(
    *names_of(
        "for_each any all position rposition max_by_key min_by_key try_for_each find find_map",
        "Iterator",
    )
)
def _with_each(asked: Asked) -> Any:
    made = iter_of(asked)
    taken, returned = work(asked, 1, [made.each])
    go_over(asked, made, taken)
    name = asked.call.name
    if name == "for_each":
        return ()
    if name == "find":
        return asked.within(prefixed(made.each, "Some.0"))
    if name.endswith("by_key"):
        # Keys are compared as well, and those are numbers mostly.
        code = asked.memory.program.function_of(behind(asked.types[1]))
        compared = cost(asked.way, Deed.ORDER, code.returns, returned) if code else None
        if compared is None:
            raise Unsupported(f"what `{name}` compares")
        asked.way.spend(made.left * compared)
        return _one(asked, made)
    if name.endswith("position"):
        return asked.within({"Some.0": made.left})
    return asked.within(returned if name == "find_map" else {})


def _one(asked: Asked, made: Iter) -> Any:
    """An item, if there is one."""
    if made.pace is Pace.EACH and not asked.choose(made.left > 0):
        return NONE
    return asked.within(prefixed(made.each, "Some.0"))


@known(*names_of("max_by min_by reduce", "Iterator"))
def _between_two(asked: Asked) -> Any:
    made = iter_of(asked)
    # What `reduce` made of some of them may be larger than any of them.
    first = {} if asked.call.name == "reduce" else made.each
    taken, returned = work(asked, 1, [first, made.each])
    go_over(asked, made, taken)
    return asked.within({}) if returned or asked.call.name == "reduce" else _one(asked, made)


@known(*names_of("max min", "Iterator"))
def _extreme(asked: Asked) -> Any:
    made, of = iter_of(asked), item_type(asked)
    if of is None:
        raise Unsupported("what an iterator gives")
    go_over(asked, made, cost(asked.way, Deed.ORDER, of, made.each))
    return _one(asked, made)


@known(*names_of("last nth", "Iterator"))
def _far(asked: Asked) -> Any:
    made = iter_of(asked)
    go_over(asked, made)
    return asked.within(prefixed(made.each, "Some.0"))


@known(*names_of("sum product count", "Iterator"))
def _total(asked: Asked) -> Any:
    made, to = iter_of(asked), behind(asked.to)
    if asked.memory.program.is_own(to):
        raise Unsupported(f"a sum of `{to}`")
    go_over(asked, made)
    if asked.call.name == "count":
        return made.left if made.pace is Pace.EACH else asked.up_to(made.left)
    return asked.any()


@known(*names_of("fold try_fold", "Iterator"))
def _folded(asked: Asked) -> Any:
    made = iter_of(asked)
    taken, _ = work(asked, 2, [{}, made.each])
    go_over(asked, made, taken)
    return asked.any()


@known(*names_of("eq ne cmp partial_cmp", "Iterator"))
def _compared(asked: Asked) -> Any:
    first, second, of = iter_of(asked, 0), iter_of(asked, 1), item_type(asked)
    if of is None:
        raise Unsupported("what an iterator gives")
    go_over(asked, first, cost(asked.way, Deed.COMPARE, of, first.each))
    go_over(asked, second, at=1)
    return asked.any()


@known(*names_of("collect", "Iterator"), "FromIterator::from_iter")
def _collected(asked: Asked) -> Any:
    made, to = iter_of(asked), behind(asked.to)
    if not asked.memory.program.is_own(to):
        go_over(asked, made)
    return gathered(asked, made, to)


def gathered(asked: Asked, made: Iter, to: Type) -> Any:
    """A collection of this type of all that an iterator gives."""
    if to.name in ("Option", "Result"):
        return _unless_bad(asked, made, to)
    if to.name == "String":
        return _text(asked, made)
    if to.name == "()":
        return ()
    if asked.memory.program.is_own(to):
        return _by_own(asked, made, to)
    len_ = made.left if made.pace is Pace.EACH else asked.up_to(made.left)
    element = asked.memory.program.element(to)
    coll = Coll(len_, asked.memory.filled(element, made.each))
    return coll if to.name in ("Vec", "[]", "VecDeque") else _ordered(asked, coll, to)


def _text(asked: Asked, made: Iter) -> Coll:
    longest = made.each.get("len", 4)
    asked.way.spend(made.left * longest if "len" in made.each else 0)
    return Coll(asked.up_to(made.left * longest))


def _by_own(asked: Asked, made: Iter, to: Type) -> Any:
    function = asked.memory.program.own(Call("from_iter", to, "FromIterator"), None)
    if function is None:
        raise Unsupported(f"a `{to}` made of what an iterator gives")
    return asked.way.enter(function, [handed(asked, made)], [asked.types[0], to])


def handed(asked: Asked, made: Iter) -> Iter:
    """An iterator as a function takes it that knows nothing of it but what it gives."""
    if not is_alike(asked.way, asked.type()):
        raise Unsupported(f"how long a `{asked.type()}` takes to drop")
    return replace(made, pace=Pace.SOME, due=made.owed, of=None)


def _ordered(asked: Asked, coll: Coll, to: Type) -> Coll:
    """A set or a map: each key is looked for, or all are sorted."""
    by = key_cost(asked, to, {"len": coll.len, **prefixed(coll.each, "each")})
    if to.name.startswith("BTree"):
        sort(asked, coll.len, by)
    else:
        asked.way.spend(coll.len * by)
    return replace(coll, len=asked.up_to(coll.len))


def _unless_bad(asked: Asked, made: Iter, to: Type) -> Any:
    """All that is in them, or the first that is an error."""
    good, bad = ("Some", "None") if to.name == "Option" else ("Ok", "Err")
    if asked.choose(asked.memory.new(Type("bool"))):
        inner = replace(made, each=under(made.each, f"{good}.0"), pace=Pace.SOME)
        return Made("", {(good, 0): gathered(asked, inner, behind(to.args[0]))}, good)
    if bad == "None":
        return NONE
    error = asked.memory.within(to.args[1], under(made.each, "Err.0"))
    return Made("", {(bad, 0): error}, bad)


@known("Extend::extend")
def _extended(asked: Asked) -> Any:
    made, coll, type_ = iter_of(asked, 1), asked.coll(), asked.type()
    go_over(asked, made, at=1)
    if type_.name == "String":
        added = gathered(asked, made, type_)
        asked.put(Coll(coll.len + added.len))
        return ()
    element = asked.memory.program.element(type_)
    each = asked.memory.most([coll.each, asked.memory.filled(element, made.each)])
    more = made.left if made.pace is Pace.EACH else asked.up_to(made.left)
    whole = Coll(coll.len + more, each)
    if type_.name not in ("Vec", "VecDeque"):
        whole = _ordered(asked, whole, type_)
    asked.put(whole)
    return ()


@known(*names_of("partition", "Iterator"))
def _parted(asked: Asked) -> Any:
    made = iter_of(asked)
    taken, _ = work(asked, 1, [made.each])
    go_over(asked, made, taken)
    parts = behind(asked.to).args
    some = replace(made, pace=Pace.SOME)
    return Made("", {("", at): gathered(asked, some, behind(of)) for at, of in enumerate(parts)})


@known(*names_of("unzip", "Iterator"))
def _unzipped(asked: Asked) -> Any:
    made = iter_of(asked)
    go_over(asked, made)
    parts = behind(asked.to).args
    each = [replace(made, each=under(made.each, str(at))) for at in range(len(parts))]
    return Made(
        "", {("", at): gathered(asked, each[at], behind(of)) for at, of in enumerate(parts)}
    )
