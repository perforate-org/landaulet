"""What goes from one piece of code to another: to a function that is called, and to the next head."""

from __future__ import annotations

from dataclasses import dataclass, field, replace
from typing import Any

from carried import renew, tie
from function import Function
from kinds import Type
from memory import Memory
from places import Part
from structure import behind
from values import Coll, Iter, Made, Most, Ref, Unsupported, join, prefixed
from world import CELL


@dataclass
class Frame:
    """What a function is given: its memory, and where what it can write to is at the caller."""

    memory: Memory
    lent: dict[str, Ref] = field(default_factory=dict)


def given(memory: Memory, function: Function, args: list[Any]) -> Frame:
    """The memory of a function that is called with these."""
    inner = Memory(memory.program, memory.world, dict(function.types), stands=function.stands)
    frame = Frame(inner)
    for local, value in zip(function.args, args, strict=True):
        inner.values[local] = _lend(memory, frame, function.types[local], value, local)
    return frame


def _lend(memory: Memory, frame: Frame, type_: Type, value: Any, name: str) -> Any:
    """The value with the callee's cells for what it refers to."""
    if isinstance(value, Ref):
        return _lend_cell(memory, frame, type_, value, name)
    if isinstance(value, Iter) and value.borrows:
        raise Unsupported("an iterator to write through given to a function")
    if not isinstance(value, Made) or not memory.program.writes(type_):
        return value
    type_ = behind(type_)
    fields = memory.program.fields(type_)
    if not fields and tie(value) is not None:
        raise Unsupported(f"something that writes given as a `{type_}`")
    for at, of in ((at, of) for at, of in fields.items() if memory.program.writes(of)):
        part = memory.part(value, type_, Part(at, of))
        called = join(name, memory.program.called(type_, at))
        value = value.but(at, _lend(memory, frame, of, part, called))
    return value


def _lend_cell(memory: Memory, frame: Frame, type_: Type, value: Ref, name: str) -> Ref:
    if type_.name != "&mut":
        raise Unsupported(f"something to write to, given as a `{type_}`")
    cell = CELL + name.lstrip(CELL)
    inner = type_.args[0]
    if memory.program.writes(inner) and not inner.is_closure:
        raise Unsupported(f"a `{type_}` given to a function")
    frame.lent[cell] = value
    frame.memory.types[cell] = inner
    frame.memory.values[cell] = _lend(memory, frame, inner, memory.read(value), cell)
    return Ref(cell)


def after(memory: Memory, ref: Ref) -> Any:
    """Anything that may be there once it was written to. A slice keeps its length."""
    type_, old = memory.type_at(ref), memory.read(ref)
    if memory.program.writes(type_):
        if not behind(type_).is_closure:
            raise Unsupported(f"a `{type_}` that may be written to")
        # It holds what it held, and only what that leads to changes.
        return renew(memory, type_, old, memory.world.fresh())
    new = memory.new(type_)
    if isinstance(new, Coll) and behind(type_).name in ("[]", "str"):
        return replace(new, len=old.len)
    return new


def spoiled(memory: Memory, value: Any) -> None:
    """Makes all that can be written through a value anything."""
    if isinstance(value, Ref):
        spoiled(memory, memory.read(value))
        memory.write(value, after(memory, value))
    elif isinstance(value, Made):
        for it in value.own.values():
            spoiled(memory, it)
    elif isinstance(value, Iter):
        for _, ref in value.borrows:
            memory.write(ref, after(memory, ref))


def sizes(memory: Memory, kept: list[str] | None = None) -> Most:
    """The sizes of all that is there, or of these locals and of what they lead to."""
    found: Most = {}
    for root, value in memory.values.items():
        if kept is None or root.startswith(CELL) or root in kept:
            found |= prefixed(memory.sizes(memory.types[root], value), root)
    return found
