"""The types of Rust as MIR writes them, and what the fields of structs are seen to be.

MIR does not say how a struct is declared. It gives the type of a field each time that it reads one, so
what is never read is not known, and does not matter.
"""

from __future__ import annotations

import re
from collections.abc import Iterator
from dataclasses import dataclass

OPEN, CLOSE = "([{<", ")]}>"


@dataclass(frozen=True)
class Type:
    """A name, as ``Vec``, ``&``, ``&mut``, ``[]``, ``()`` or ``cost::Cost``, and what it is of."""

    name: str
    args: tuple[Type, ...] = ()

    def __str__(self) -> str:
        args = ", ".join(map(str, self.args))
        if self.name in ("&", "&mut", "*"):
            return f"{self.name}{' ' if self.name == '&mut' else ''}{args}"
        if self.name == "[]":
            return f"[{'; '.join(map(str, self.args))}]"
        if self.name == "()":
            return f"({args})"
        return f"{self.name}<{args}>" if args else self.name

    def within(self) -> Iterator[Type]:
        """It and every type that it is made of."""
        yield self
        for it in self.args:
            yield from it.within()

    @property
    def behind(self) -> Type:
        """What it refers to, through any number of references."""
        return self.args[0].behind if self.name in ("&", "&mut", "Box") else self

    @property
    def is_closure(self) -> bool:
        return self.name.startswith("{closure@")


@dataclass(frozen=True)
class Item:
    """The one function that a type is of, as the compiler writes it."""

    given: list[str]
    returns: str
    path: str


def item_of(type_: Type) -> Item | None:
    found = ITEM.fullmatch(type_.name)
    return Item(split(found[1]), found[2] or "()", found[3]) if found else None


ITEM = re.compile(r"fn (?:for<.*?> )?fn\((.*?)\)(?: -> (.*))? \{(.*)\}", re.DOTALL)

# Any iterator, or what makes one, of which it is only known what it gives.
ANY_ITERATOR = "iter::Any"

UNIT = Type("()")
BOOL = Type("bool")


def split(text: str, by: str = ",") -> list[str]:
    """The parts of a list, without those of the lists in it."""
    parts, depth, start, at = [], 0, 0, 0
    while at < len(text):
        sign = text[at]
        if sign == '"' or (sign == "'" and re.match(r"'(\\.[^']*|[^\\])'", text[at:])):
            at = _quoted(text, at)
            continue
        if sign in OPEN:
            depth += 1
        elif sign in CLOSE and text[at - 1] not in "-=":
            depth -= 1
        elif depth == 0 and text.startswith(by, at):
            parts.append(text[start:at].strip())
            start = at + len(by)
        at += 1
    last = text[start:].strip()
    return [*parts, last] if last else parts


def _quoted(text: str, at: int) -> int:
    """Where what is quoted from there on is over."""
    end = at + 1
    while text[end] != text[at]:
        end += 2 if text[end] == "\\" else 1
    return end + 1


def parted(text: str) -> tuple[str, str]:
    """What stands between the brackets that it starts with, and what follows them."""
    depth = 0
    for at, sign in enumerate(text):
        if sign in OPEN:
            depth += 1
        elif sign in CLOSE and text[at - 1] not in "-=":
            depth -= 1
            if not depth:
                return text[1:at], text[at + 1 :]
    return text[1:], ""


# Where a field is: the variant of an enum, empty for a struct, and its place.
Field = tuple[str, int]

# What the standard library's types are made of, each field with which of its types it is of.
KNOWN: dict[str, list[tuple[Field, int]]] = {
    "Option": [(("Some", 0), 0)],
    "Result": [(("Ok", 0), 0), (("Err", 0), 1)],
    "ControlFlow": [(("Break", 0), 0), (("Continue", 0), 1)],
    "ops::Range": [(("", 0), 0), (("", 1), 0)],
    "RangeInclusive": [(("", 0), 0), (("", 1), 0)],
    "RangeFrom": [(("", 0), 0)],
    "RangeTo": [(("", 0), 0)],
    "RangeToInclusive": [(("", 0), 0)],
    "RangeFull": [],
    "Ordering": [],
}

# What their fields are called, where they have names.
FIELDS = {
    (name, ("", at)): called
    for name, fields in {
        "ops::Range": ["start", "end"],
        "RangeInclusive": ["start", "end"],
        "RangeFrom": ["start"],
        "RangeTo": ["end"],
        "RangeToInclusive": ["end"],
    }.items()
    for at, called in enumerate(fields)
}

# Their variants, in the order of their numbers.
VARIANTS = {
    "Option": ["None", "Some"],
    "Result": ["Ok", "Err"],
    "ControlFlow": ["Continue", "Break"],
}
