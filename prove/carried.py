"""What goes from one head of a loop to the next: the same places, with anything in them."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

from kinds import Type
from memory import Memory
from places import Part
from structure import behind
from values import At, Iter, Made, Ref, Unsupported, join
from world import CELL, World


class Turn:
    """Gives what is still needed at a head the same names whatever way led there."""

    def __init__(self, memory: Memory, needed: list[str]) -> None:
        self._old = memory
        self._names: dict[str, str] = {}
        locals_ = {it: of for it, of in memory.types.items() if not it.startswith(CELL)}
        self.memory = replace(memory, types=locals_, values={})
        given_ = [it for it in memory.values if it.startswith(f"{CELL}_")]
        for root in [*needed, *given_]:
            if root in memory.values:
                self._keep(root, root)

    def _keep(self, root: str, name: str) -> None:
        if root in self._names:
            return
        self._names[root] = name
        self.memory.types[name] = self._old.types[root]
        # Its place, before those of what it leads to.
        self.memory.values[name] = None
        self.memory.values[name] = self._moved(self._old.values[root])

    def _moved(self, value: Any) -> Any:
        if isinstance(value, Ref):
            return self._ref(value)
        if isinstance(value, Iter):
            return replace(value, borrows=tuple((at, self._ref(it)) for at, it in value.borrows))
        if isinstance(value, Made):
            return replace(value, own={at: self._moved(it) for at, it in value.own.items()})
        return value

    def _ref(self, ref: Ref) -> Ref:
        is_fixed = not ref.root.startswith(CELL) or ref.root.startswith(f"{CELL}_")
        self._keep(ref.root, ref.root if is_fixed else f"{CELL}{len(self._names)}")
        return replace(ref, root=self._names[ref.root])


def tie(value: Any) -> Any:
    """What of a value cannot change from turn to turn: what it leads to."""
    if isinstance(value, Ref):
        return value.root, tuple(it if isinstance(it, Part) else None for it in value.path)
    if isinstance(value, Iter):
        return tuple((at, tie(it)) for at, it in value.borrows) or None
    if isinstance(value, Made):
        own = {at: tie(it) for at, it in value.own.items()}
        return tuple(sorted((at, it) for at, it in own.items() if it is not None)) or None
    return None


def ties(memory: Memory) -> dict[str, Any]:
    return {root: tie(value) for root, value in memory.values.items()}


def renewed(arrived: Memory, world: World, label: str) -> Memory:
    """Any state at a head that leads to the same places as one that got there."""
    memory = replace(arrived, world=world, types=dict(arrived.types), values={})
    for root, value in arrived.values.items():
        memory.values[root] = renew(memory, arrived.types[root], value, _named(label, root))
    return memory


def _named(label: str, root: str) -> str:
    return f"{label} {root}"


def renew(memory: Memory, type_: Type, value: Any, label: str) -> Any:
    """Anything in place of what may change from turn to turn."""
    if isinstance(value, Ref):
        path = (At(memory.length()) if isinstance(it, At) else it for it in value.path)
        return Ref(value.root, tuple(path))
    if isinstance(value, Iter):
        return _renewed_iter(memory, value, label)
    if isinstance(value, Made) and tie(value) is not None:
        return _renewed_parts(memory, behind(type_), value, label)
    if type_.name == "&mut" or memory.program.writes(type_):
        raise Unsupported(f"a `{type_}` that leads elsewhere")
    return memory.any(type_, label)


def _renewed_iter(memory: Memory, value: Iter, label: str) -> Iter:
    def number(*names: str, most: int = 2**200) -> Any:
        return memory.world.number(join(label, *names), 0, most)

    each = {it: number("each", it, most=2**63) for it in value.each}
    due = None if value.due is None else number("due")
    return replace(value, left=number("left"), each=each, due=due, of=None)


def _renewed_parts(memory: Memory, type_: Type, value: Made, label: str) -> Made:
    """The parts that lead to something lead there still, and the others may be anything."""
    fields = memory.program.fields(type_)
    own = {}
    for at, it in value.own.items():
        if tie(it) is not None:
            own[at] = renew(memory, fields[at], it, join(label, memory.program.called(type_, at)))
    return Made(label, own)
