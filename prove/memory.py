"""What the locals of a function hold, and what they borrow."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, replace
from typing import Any

import iterators
from anything import Anything
from generics import put
from kinds import UNIT, Type
from places import Part
from structure import SIGNED, behind, length
from values import (
    At,
    Code,
    Coll,
    Iter,
    Made,
    Most,
    Number,
    Ref,
    Unsupported,
    join,
    prefixed,
)
from world import MOST, World


@dataclass
class Memory(Anything):
    """Locals, and the cells that references lead to. The names of cells start with a ``*``."""

    def copy(self, world: World) -> Memory:
        return replace(self, world=world, types=dict(self.types), values=dict(self.values))

    def type(self, text: str) -> Type:
        """A type as the function writes it."""
        return put(self.program.type(text), self.stands)

    def type_at(self, ref: Ref) -> Type:
        type_ = self.types[ref.root]
        for step in ref.path:
            type_ = step.type if isinstance(step, Part) else self.program.element(behind(type_))
        return type_

    def read(self, ref: Ref) -> Any:
        if ref.root not in self.values:
            return self._empty(self.types.get(ref.root, UNIT))
        value, type_ = self.values[ref.root], self.types[ref.root]
        for step in ref.path:
            if isinstance(step, Part):
                value, type_ = self.part(value, type_, step), step.type
            else:
                type_ = self.program.element(behind(type_))
                value = self.load(value, step.index, type_)
        return value

    def _empty(self, type_: Type) -> Any:
        """What was never set, which is so where there is nothing to set."""
        if type_.is_closure and not self.program.fields(type_):
            return Code(type_)
        raise Unsupported("something that was not set")

    def load(self, coll: Any, index: Number, type_: Type) -> Any:
        """An element."""
        if not isinstance(coll, Coll):
            raise Unsupported(f"an element of the type `{type_}`")
        if coll.items is not None and isinstance(index, int):
            return coll.items[coll.start + index]
        return self.within(type_, coll.each)

    def part(self, value: Any, type_: Type, step: Part) -> Any:
        """A field. One that the variant at hand does not have may be anything."""
        if isinstance(value, Ref) and step.type.name in ("Unique", "NonNull"):
            return value
        if not isinstance(value, Made):
            raise Unsupported(f"a field of `{type_}`")
        if step.at in value.own:
            return value.own[step.at]
        if not value.label:
            return self.new(step.type)
        return self.any(step.type, join(value.label, self.program.called(behind(type_), step.at)))

    def variant(self, type_: Type, value: Made) -> Number:
        """The number of the variant."""
        variants = self.program.variants(type_)
        if value.variant in variants:
            return variants.index(value.variant)
        label = value.label if value.label and value.variant is None else self.world.fresh()
        return self.world.number(f"{label}.#", 0, max(len(variants) - 1, 0) or MOST)

    def write(self, ref: Ref, value: Any) -> None:
        old = self.values.get(ref.root, Made())
        self.values[ref.root] = self._with(old, self.types[ref.root], ref.path, value)

    def _with(self, old: Any, type_: Type, path: tuple[Part | At, ...], value: Any) -> Any:
        """What is there, with another value at the end of the path."""
        if not path:
            return value
        step, *rest = path
        if isinstance(step, Part):
            inner = self.part(old, type_, step) if rest else None
            return old.but(step.at, self._with(inner, step.type, tuple(rest), value))
        element = self.program.element(behind(type_))
        inner = self.load(old, step.index, element) if rest else None
        return self.stored(old, step.index, element, self._with(inner, element, tuple(rest), value))

    def stored(self, coll: Coll, index: Number, type_: Type, value: Any) -> Coll:
        """A collection in which one element is set."""
        items = coll.items if isinstance(index, int) else None
        if items is not None:
            items[coll.start + index] = value
        each = self.most([coll.each, self.measured(type_, value)])
        return replace(coll, each=each, items=items)

    def empty(self, type_: Type) -> Coll:
        """A collection of this type with nothing in it."""
        names = self.program.lengths(self.program.element(type_))
        return Coll(0, dict.fromkeys(names, 0), [])

    def most(self, each: Iterable[Most]) -> Most:
        """The largest of some. What is not in one of them may be anything."""
        first, *rest = each
        for other in rest:
            first = {
                it: self.world.larger(size, other[it]) for it, size in first.items() if it in other
            }
        return first

    def measured(self, type_: Type, value: Any) -> Most:
        """The lengths in a value, by name."""
        wanted = set(self.program.lengths(type_))
        return {it: size for it, size in self.sizes(type_, value).items() if it in wanted}

    def sizes(self, type_: Type, value: Any, within: tuple[Type, ...] = ()) -> Most:
        """The numbers that tell how large something is, by name."""
        type_ = behind(type_)
        if isinstance(value, Coll):
            each = prefixed(value.each, "each")
            return each if length(type_) is not None else {"len": value.len} | each
        if isinstance(value, Iter):
            has_due = value.due is not None or iterators.works(type_)
            due = {"due": value.owed} if has_due else {}
            return {"left": value.left, **due, **prefixed(value.each, "each")}
        if isinstance(value, Made):
            return {} if type_ in within else self._parts(type_, value, within)
        if type_.name in SIGNED or isinstance(value, (Ref, Code, tuple)):
            return {}
        return self.world.counted(value)

    def _parts(self, type_: Type, value: Made, within: tuple[Type, ...]) -> Most:
        sizes: Most = {}
        for at, of in self.program.fields(type_).items():
            if value.variant is not None and at[0] and at[0] != value.variant:
                found = dict.fromkeys((it for it, _ in self.program.leaves(of)), 0)
            elif not self.program.writes(of) or at in value.own:
                part = self.part(value, type_, Part(at, of))
                found = self.sizes(of, part, (*within, type_))
            else:
                found = {}
            sizes |= prefixed(found, self.program.called(type_, at))
        return sizes
