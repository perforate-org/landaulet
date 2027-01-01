"""A call of a function of the standard library, and the table of those that are known."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from calls import Call
from kinds import Type
from memory import Memory
from structure import behind
from values import Coll, Iter, Made, Most, Number, Ref, Unsupported

if TYPE_CHECKING:
    from walk import Way


@dataclass
class Asked:
    """A call, with what it is given."""

    way: Way
    call: Call
    args: list[Any]
    types: list[Type]
    # The type of what it returns.
    to: Type

    @property
    def memory(self) -> Memory:
        return self.way.memory

    @property
    def of(self) -> Type:
        """The type that it is called on."""
        return behind(self.call.of) if self.call.of else Type("()")

    def held(self, at: int = 0) -> Any:
        """An argument, or what it leads to."""
        value = self.args[at]
        return self.memory.read(value) if isinstance(value, Ref) else value

    def type(self, at: int = 0) -> Type:
        """The type of that."""
        type_ = behind(self.types[at])
        return behind(type_.args[0]) if type_.name == "&mut" else type_

    def coll(self, at: int = 0) -> Coll:
        value = self.held(at)
        if not isinstance(value, Coll):
            raise Unsupported(f"`{self.call}` of something without a length")
        return value

    def put(self, value: Any, at: int = 0) -> None:
        ref = self.args[at]
        if not isinstance(ref, Ref):
            raise Unsupported(f"`{self.call}` writes to something unknown")
        self.memory.write(ref, value)

    def element(self, at: int = 0) -> Type:
        return self.memory.program.element(self.type(at))

    def sizes(self, at: int = 0) -> Most:
        return self.memory.sizes(self.type(at), self.held(at))

    def any(self) -> Any:
        """Anything that it may return."""
        return self.memory.new(self.to)

    def within(self, most: Most) -> Any:
        """Anything that it may return with no more than these sizes."""
        return self.memory.within(self.to, most)

    def some(self, value: Any) -> Made:
        return Made("", {("Some", 0): value}, "Some")

    def choose(self, condition: Any) -> bool:
        return self.way.choose(condition)

    def up_to(self, most: Number) -> Number:
        """Any number that is no larger."""
        name = self.memory.world.fresh()
        self.memory.world.bound(name, most)
        return self.memory.any(Type("usize"), name)


NONE = Made(variant="None")

Do = Callable[[Asked], Any]
KNOWN: dict[str, Do] = {}


def names_of(names: str, *kinds: str) -> list[str]:
    """Each of these names with each of these types before it."""
    return [f"{kind}::{name}" for kind in kinds for name in names.split()]


def known(*names: str) -> Callable[[Do], Do]:
    """Says which functions of the standard library one tells about: by the last two parts of the path,
    the first of which is a trait, a type or a module."""

    def add(do: Do) -> Do:
        KNOWN.update(dict.fromkeys(names, do))
        return do

    return add


def call(way: Way, called: Call, args: list[tuple[Any, Type]], to: Type) -> Any:
    asked = Asked(way, called, [it for it, _ in args], [of for _, of in args], to)
    for name in _names(asked):
        if do := KNOWN.get(name):
            return do(asked)
    raise Unsupported(
        f"a call of `{called.trait or ''}{'::' if called.trait else ''}{called.name}` of `{called.of or called.path}`"
    )


def _names(asked: Asked) -> list[str]:
    called = asked.call
    if called.trait:
        return [f"{called.trait}::{called.name}"]
    if called.of:
        kinds = [called.of.name, asked.of.name]
        return [f"{it}::{called.name}" for it in kinds] + [f"{asked.of.name}::*"]
    return ["::".join(called.path.split("::")[-2:])]


def iterator(asked: Asked, at: int = 0) -> Iter:
    value = asked.held(at)
    if not isinstance(value, Iter):
        raise Unsupported(f"`{asked.call}` of something that is no iterator")
    return value
