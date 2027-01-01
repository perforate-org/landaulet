"""Calls of what is given to the standard library to call."""

from __future__ import annotations

from typing import Any

from frames import spoiled
from function import Function
from kinds import Type, item_of
from library.amounts import amount
from library.asked import Asked, known
from places import Part
from proved import Proved
from relations import GIVEN, Kind
from values import Code, Coll, Made, Most, Number, Ref, Unsupported, prefixed, under


def _code(asked: Asked, at: int) -> Type:
    value = asked.args[at]
    return value.type if isinstance(value, Code) else asked.types[at].behind


def invoke(asked: Asked, at: int, args: list[tuple[Any, Type]], to: Type) -> Any:
    """Calls the argument at that place once, with these."""
    code = _code(asked, at)
    function = asked.memory.program.function_of(code)
    if function is None:
        item = item_of(code)
        if not item:
            raise Unsupported(f"a call of a `{code}`")
        return asked.way.called(asked.memory.program.call(item.path), args, to)
    values = [it for it, _ in args]
    env = environment(asked, function, at)
    types = [*([code] if env else []), *(of for _, of in args), to]
    return asked.way.enter(function, [*env, *values], types)


def environment(asked: Asked, function: Function, at: int) -> list[Any]:
    """What a closure holds, as its own first argument."""
    if not function.types["_1"].behind.is_closure:
        return []
    value = asked.args[at]
    value = Made() if isinstance(value, Code) else value
    if function.types["_1"].name == "&mut" and not isinstance(value, Ref):
        cell = f"*{asked.memory.world.fresh()}"
        asked.memory.types[cell] = function.types["_1"].args[0]
        asked.memory.values[cell] = value
        return [Ref(cell)]
    if isinstance(value, Ref) and function.types["_1"].name != "&mut":
        return [asked.memory.read(value)]
    return [value]


def work(asked: Asked, at: int, args: list[Most]) -> tuple[Number, Most]:
    """What one call of it takes at most, and the sizes of what it returns, for arguments of no more than
    these sizes. What it can write to may be anything from now on."""
    code = _code(asked, at)
    function = asked.memory.program.function_of(code)
    if function is None:
        return _foreign(asked, code, args)
    held = environment(asked, function, at)
    sizes = _held_sizes(asked, function, held)
    for local, most in zip(function.args[len(held) :], args, strict=False):
        sizes |= prefixed(most, local)
    spoiled(asked.memory, asked.args[at])
    taken = amount(asked.way, function, sizes)
    return taken, _returned(asked.memory.program.proved[function.name], sizes)


def _held_sizes(asked: Asked, function: Function, held: list[Any]) -> Most:
    memory = asked.memory
    sizes: Most = {}
    for local, value in zip(function.args, held, strict=False):
        value = memory.read(value) if isinstance(value, Ref) else value
        name = f"*{local}" if function.types[local].name == "&mut" else local
        sizes |= prefixed(memory.sizes(function.types[local].behind, value), name)
    return sizes


def _returned(known: Proved, sizes: Most) -> Most:
    """What the sizes of what a function returns are at most, for what it is given."""
    made: Most = {}
    for it in known.returns:
        given = it.names[1].removeprefix(GIVEN) if len(it.names) > 1 else ""
        if it.kind in (Kind.LESS, Kind.AT_MOST) and given in sizes:
            made.setdefault(it.names[0], sizes[given])
    most = {name: known.most(name, sizes) for name in known.sizes}
    made |= {name: it for name, it in most.items() if it is not None}
    return {name[3:]: it for name, it in made.items() if name.startswith("_0")}


def _foreign(asked: Asked, code: Type, args: list[Most]) -> tuple[Number, Most]:
    """The same for a function of the standard library."""
    item = item_of(code)
    if not item:
        raise Unsupported(f"a call of a `{code}`")
    program, way = asked.memory.program, asked.way
    types = [asked.memory.type(it) for it in item.given]
    given = [(_largest(asked, of, most), of) for of, most in zip(types, args, strict=False)]
    before, calls, way.steps = way.steps, len(way.calls), 0
    to, called = asked.memory.type(item.returns), program.call(item.path)
    made = way.called(called, given, to)
    taken, way.steps = way.steps, before
    exact = all("len" in most or not any(it.endswith("len") for it in most) for most in args)
    if not (isinstance(taken, int) or exact) or len(way.calls) != calls:
        raise Unsupported(f"how long `{item.path}` takes for each")
    return taken, asked.memory.sizes(to, made) if called.name in GROWING else {}


# What returns no more the less it is given.
GROWING = {
    "deref",
    "as_str",
    "as_slice",
    "as_ref",
    "borrow",
    "into",
    "from",
    "len",
    "iter",
    "as_bytes",
}


def _largest(asked: Asked, type_: Type, most: Most) -> Any:
    """Something of exactly these sizes."""
    if "len" in most:
        return Coll(most["len"], under(most, "each"))
    return most[""] if "" in most else asked.memory.within(type_, most)


@known("FnOnce::call_once", "FnMut::call_mut", "Fn::call")
def _called(asked: Asked) -> Any:
    """Calls a parameter of a function, where it is known what that stands for."""
    given, tuple_ = asked.held(1), asked.type(1)
    args = [
        (asked.memory.part(given, tuple_, Part(("", at), of)), of)
        for at, of in enumerate(tuple_.args)
    ]
    return invoke(asked, 0, args, asked.to)
