"""What the types of a program are made of."""

from __future__ import annotations

import functools
from collections.abc import Iterator
from dataclasses import dataclass, field
from enum import Enum

import kinds
from generics import held, put
from kinds import KNOWN, Field, Type
from names import Names
from sources import Sources, resolved
from values import Unsupported, join

# The numbers that are understood, with their bits. Landaulet counts on 64-bit machines.
UNSIGNED = {"usize": 64, "u128": 128, "u64": 64, "u32": 32, "u16": 16, "u8": 8}


SIGNED = {"isize": 64, "i128": 128, "i64": 64, "i32": 32, "i16": 16, "i8": 8}


BITS = UNSIGNED | SIGNED


# What has a length, and what each of its elements is.
COLLECTIONS = {"Vec", "[]", "VecDeque", "BTreeMap", "BTreeSet", "HashMap", "HashSet", "BinaryHeap"}


TEXTS = {"str", "String"}


BORROWS = {"&", "Box", "Rc", "Arc"}


RANGES = ("ops::Range", "RangeInclusive")


U8 = Type("u8")


class Leaf(Enum):
    """What a size is."""

    LENGTH = "length"
    NUMBER = "number"


def behind(type_: Type) -> Type:
    """What it stands for: the type itself, or what it borrows."""
    while type_.name in BORROWS and type_.args:
        type_ = type_.args[0]
    return type_


def is_sized(type_: Type) -> bool:
    return type_.name in TEXTS or (type_.name in COLLECTIONS and bool(type_.args))


def length(type_: Type) -> int | None:
    """The length of an array, which is part of its type."""
    if type_.name == "[]" and len(type_.args) > 1:
        return int(type_.args[1].name) if type_.args[1].name.isdigit() else None
    return None


@dataclass(eq=False)
class Structure:
    """What values are made of, as far as the source and the statements tell."""

    names: Names
    sources: Sources
    # The types of fields that some statement reads.
    seen: dict[Type, dict[Field, Type]] = field(default_factory=dict)

    def __post_init__(self) -> None:
        self.type = self.names.read

    @functools.cache  # noqa: B019
    def fields(self, type_: Type) -> dict[Field, Type]:
        """What a value of this type is made of, as far as that is known."""
        if type_.name == "()":
            return {("", at): it for at, it in enumerate(type_.args)}
        if known := KNOWN.get(type_.name):
            return {at: type_.args[of] for at, of in known if of < len(type_.args)}
        declared = self.sources.declared(type_.name)
        fields = resolved(declared, type_, self.type) if declared else {}
        if type_.is_closure:
            seen = self.seen.get(Type(type_.name), {})
            return {at: put(it, held(type_)) for at, it in sorted(seen.items())}
        return dict(sorted((fields | self.seen.get(type_, {})).items()))

    def knows(self, type_: Type) -> bool:
        """Whether all that it is made of is known."""
        return type_.name == "()" or type_.name in KNOWN or self.is_own(type_)

    def is_slice(self, type_: Type) -> bool:
        """Whether an iterator gets to any place of it at once."""
        return type_.name in ("slice::Iter", "slice::IterMut", "vec::IntoIter", *RANGES)

    def is_own(self, type_: Type) -> bool:
        return self.sources.declared(type_.name) is not None

    def called(self, type_: Type, at: Field) -> str:
        """The name of a field, with its variant."""
        variant, place = at
        declared = self.sources.declared(type_.name)
        names = declared.fields if declared else {}
        name = names[at][0] if at in names else kinds.FIELDS.get((type_.name, at), str(place))
        return join(variant, name)

    def variants(self, type_: Type) -> list[str]:
        declared = self.sources.declared(type_.name)
        return kinds.VARIANTS.get(type_.name, declared.variants if declared else [])

    def element(self, type_: Type) -> Type:
        """What something with a length is of."""
        if type_.name in TEXTS:
            return U8
        if type_.name not in COLLECTIONS or not type_.args:
            raise Unsupported(f"an element of `{type_}`")
        return Type("()", type_.args[:2]) if type_.name.endswith("Map") else type_.args[0]

    @functools.cache  # noqa: B019
    def leaves(self, type_: Type) -> tuple[tuple[str, Leaf], ...]:
        """The names of the sizes that a value of this type has."""
        return tuple(self._leaves(type_, ()))

    def _leaves(self, type_: Type, within: tuple[Type, ...]) -> Iterator[tuple[str, Leaf]]:
        type_ = behind(type_)
        if type_.name in UNSIGNED:
            yield "", Leaf.NUMBER
        elif is_sized(type_):
            if length(type_) is None:
                yield "len", Leaf.LENGTH
            each = self._leaves(self.element(type_), within)
            yield from ((join("each", name), leaf) for name, leaf in each if leaf is Leaf.LENGTH)
        elif type_ not in within:
            for at, of in self.fields(type_).items():
                each = self._leaves(of, (*within, type_))
                yield from ((join(self.called(type_, at), name), leaf) for name, leaf in each)

    def lengths(self, type_: Type) -> list[str]:
        return [name for name, leaf in self.leaves(type_) if leaf is Leaf.LENGTH]

    @functools.cache  # noqa: B019
    def writes(self, type_: Type) -> bool:
        """Whether something outside of a value of this type may be written through it."""
        return self._writes(type_, ())

    def _writes(self, type_: Type, within: tuple[Type, ...]) -> bool:
        if type_.name == "&mut" or type_.name.startswith(("dyn ", "impl ")):
            return True
        if type_.name == "&" or type_ in within:
            return False
        # The arguments of a closure say what the parameters around it stand for, not what it holds.
        args = () if type_.is_closure else type_.args
        inner = [*args, *self.fields(type_).values()]
        return any(self._writes(it, (*within, type_)) for it in inner)
