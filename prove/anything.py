"""Values of which nothing is known but their types, and how large they are at most."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

import iterators
from generics import Stands
from kinds import UNIT, Type
from program import Program
from structure import BITS, behind, is_sized, length
from values import Coll, Iter, Made, Most, Number, Ref, Unsupported, join
from world import CELL, MOST, World, span


@dataclass
class Anything:
    """Makes any value of a type, as unknowns or as numbers by chance."""

    program: Program
    world: World
    types: dict[str, Type]
    values: dict[str, Any] = field(default_factory=dict)
    # What the parameters of the function stand for.
    stands: Stands = field(default_factory=dict)

    def any(self, type_: Type, label: str) -> Any:
        """Anything that a value of this type can be. Its parts have their names after the label."""
        type_ = behind(type_)
        if type_.name == "bool":
            return self.world.truth(label)
        if type_.name in BITS:
            return self.world.number(label, *span(type_.name))
        if type_.name == "&mut":
            return self._cell(type_.args[0], CELL + label.lstrip(CELL))
        return self._many(type_, label) if is_sized(type_) else self._other(type_, label)

    def _many(self, type_: Type, label: str) -> Coll:
        static = length(type_)
        len_ = self._length(join(label, "len")) if static is None else static
        return Coll(len_, self._each(self.program.element(type_), label))

    def _other(self, type_: Type, label: str) -> Any:
        if type_ == UNIT:
            return ()
        item = iterators.item(self.program, type_)
        known = item is None or type_.name in ("ops::Range", "RangeInclusive")
        return self._made(type_, label) if known else self._iter(type_, item, label)

    def _made(self, type_: Type, label: str) -> Made:
        """What it leads to is made at once, as it is what the caller lends."""
        own = {
            at: self.any(of, join(label, self.program.called(type_, at)))
            for at, of in (self.program.fields(type_).items() if self.program.writes(type_) else ())
            if self.program.writes(of)
        }
        return Made(label, own)

    def _cell(self, type_: Type, name: str) -> Ref:
        if name not in self.values:
            self.types[name] = type_
            self.values[name] = self.any(type_, name)
        return Ref(name)

    def _length(self, name: str) -> Number:
        return self.world.number(name, 0, MOST)

    def _each(self, element: Type, label: str) -> Most:
        names = self.program.lengths(element)
        return {it: self._length(join(label, "each", it)) for it in names}

    def _iter(self, type_: Type, item: Type, label: str) -> Iter:
        if self.program.writes(type_):
            raise Unsupported(f"what `{type_}` writes to")
        left = self._length(join(label, "left"))
        due = self._length(join(label, "due")) if iterators.works(type_) else None
        return Iter(left, self._each(item, label), due, iterators.pace(type_))

    def new(self, type_: Type) -> Any:
        return self.any(type_, self.world.fresh())

    def length(self) -> Number:
        """Any length."""
        return self._length(self.world.fresh())

    def within(self, type_: Type, each: Most) -> Any:
        """Anything of this type that holds no more than this."""
        label = self.world.fresh()
        for name, most in each.items():
            self.world.bound(join(label, name), most)
        return self.any(type_, label)

    def filled(self, type_: Type, each: Most) -> Most:
        """This with a size for each length that something of this type has."""
        names = self.program.lengths(type_)
        item = iterators.item(self.program, behind(type_))
        if item is not None:
            names = ["left", *(join("each", it) for it in self.program.lengths(item))]
            names += ["due"] if iterators.works(behind(type_)) else []
        return {it: each[it] if it in each else self.length() for it in names}
