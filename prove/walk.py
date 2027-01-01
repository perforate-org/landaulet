"""Runs pieces of a function, on numbers or on z3 terms.

A piece goes from the entry of a function or the head of a loop to the next head or the end. What it
costs is a step for each head that it gets to, and what the functions it calls cost. A function pays
a step for being entered itself.
"""

from __future__ import annotations

import functools
import re
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any, Protocol

import z3

import library
from mir import BITS, Function
from values import Element, Maybe, Range, Ref, Slice, Unsupported, Vec, element, sized


class Panic(Exception):
    """The program stops here."""


class Dead(Exception):
    """Nothing gets here."""


class World(Protocol):
    """What tells numbers from unknowns."""

    def choose(self, way: Way, condition: Any) -> bool: ...
    def any(self, way: Way, type_: str) -> Any: ...
    def load(self, way: Way, slice_: Slice, at: Any, type_: str) -> Any: ...
    def store(self, slice_: Slice, at: Any, value: Any) -> None: ...
    def times(self, way: Way, a: Any, b: Any, bits: int) -> Any: ...
    def divide(self, way: Way, a: Any, b: Any, type_: str) -> tuple[Any, Any]: ...
    def call(self, way: Way, name: str, args: list[Any]) -> Any: ...


@dataclass
class Way:
    """One way through a piece."""

    function: Function
    functions: dict[str, Function]
    world: World
    state: dict[str, Any]
    steps: int = 0
    # The functions called, with what they are given.
    calls: list[tuple[str, list[Any]]] = field(default_factory=list)
    # Where it goes: a head, or `None` at the end.
    to: str | None = None
    returns: bool = False

    def choose(self, condition: Any) -> bool:
        return condition if isinstance(condition, bool) else self.world.choose(self, condition)

    def need(self, condition: Any) -> None:
        """Panics if it does not hold."""
        if not self.choose(condition):
            raise Panic

    def borrowed(self, value: Any) -> Any:
        return self.state[value.local] if isinstance(value, Ref) else value

    def wrapped(self, number: Any, type_: str) -> Any:
        """A sum or a difference as the machine has it."""
        top = 2 ** BITS[type_]
        if isinstance(number, int):
            return number % top
        if self.choose(z3.And(number >= 0, number < top)):
            return number
        return number + top if self.choose(number < 0) else number - top

    def compute(self, sign: str, a: Any, b: Any, type_: str) -> Any:
        if sign in COMPARE:
            return COMPARE[sign](a, b)
        if type_ not in BITS:
            raise Unsupported(f"{sign} of {type_}")
        if sign in ("Add", "Sub"):
            return self.wrapped(a + b if sign == "Add" else a - b, type_)
        if sign == "Mul":
            return self.world.times(self, a, b, BITS[type_])
        quotient, rest = self.world.divide(self, a, b, type_)
        return quotient if sign == "Div" else rest

    def go(self, block: str) -> None:
        """Goes on to the next head or the end."""
        try:
            while self.to is None and not self.returns:
                following = self._block(block)
                if following in self.function.heads:
                    self.steps += 1
                    self.to = following
                block = following
        except Panic:
            pass

    def _block(self, block: str) -> str:
        following = None
        for line in self.function.blocks[block]:
            following = self._line(line)
        if following is None and not self.returns:
            raise Unsupported(f"a block that ends with `{self.function.blocks[block][-1]}`")
        return following or block

    def _line(self, line: str) -> str | None:
        do, parts = _read("line", line)
        return do(self, *parts)

    def _return(self) -> None:
        self.returns = True

    def _goto(self, to: str) -> str:
        return to

    def _nothing(self) -> None:
        return None

    def _never(self) -> None:
        raise Dead

    def _panic(self, _: str) -> None:
        raise Panic

    def _switch(self, on: str, cases: str) -> str:
        value = self.operand(on)
        for case, to in re.findall(r"(\w+): (bb\d+)", cases):
            if case == "otherwise" or self.choose(_is(value, int(case))):
                return to
        raise Dead

    def _assert(self, negated: str, on: str, to: str) -> str:
        value = self.operand(on)
        self.need(_not(value) if negated else value)
        return to

    def _call(self, to: str, name: str, args: str, following: str) -> str:
        given = [self.operand(it) for it in args.split(", ")] if args else []
        if name in self.functions:
            if any(isinstance(it, Ref) for it in given):
                raise Unsupported("a borrowed local given to a function")
            self.calls.append((name, given))
            self.state[to] = self.world.call(self, name, given)
        else:
            self.state[to] = library.call(self, name, given)
            # What is no number may take long to drop.
            if isinstance(self.state[to], Vec) and not sized(self.function.types[to]):
                raise Unsupported(f"the type `{self.function.types[to]}`")
        return following

    def _set_element(self, slice_: str, at: str, value: str) -> None:
        type_ = element(self.function.types[slice_])
        self.world.store(self.state[slice_], self.state[at], self.value(value, type_))

    def _set(self, to: str, value: str) -> None:
        self.state[to] = self.value(value, self.function.types[to])

    def value(self, text: str, type_: str) -> Any:
        """What stands on the right of a `=`."""
        do, parts = _read("value", text)
        return do(self, type_, *parts)

    def operand(self, text: str) -> Any:
        do, parts = _read("operand", text)
        try:
            return do(self, *parts)
        except (KeyError, AttributeError) as error:
            raise Unsupported(f"`{text}`") from error

    def _computed(self, type_: str, sign: str, a: str, b: str) -> Any:
        return self.compute(sign, self.operand(a), self.operand(b), type_)

    def _not(self, _: str, of: str) -> Any:
        value = self.operand(of)
        if not isinstance(value, bool) and not z3.is_bool(value):
            raise Unsupported("the bits of a number turned")
        return _not(value)

    def _which(self, _: str, of: str) -> int:
        value = self.state[of]
        if not isinstance(value, Maybe):
            raise Unsupported("an enum other than `Option`")
        return int(value.is_some)

    def _range(self, _: str, kind: str, parts: str) -> Range:
        ends = dict(re.findall(r"(start|end): ((?:copy|move|const) \w+)", parts))
        given = {name: self.operand(it) for name, it in ends.items()}
        return Range(given.get("start"), given.get("end"))

    def _element(self, slice_: str, at: str) -> Any:
        held = element(self.function.types[slice_])
        return self.world.load(self, self.state[slice_], self.state[at], held)

    def _behind(self, of: str) -> Any:
        value = self.state[of]
        if isinstance(value, Element):
            return value.value
        if isinstance(value, Slice):
            return value
        raise Unsupported(f"what `{self.function.types[of]}` points to")


COMPARE: dict[str, Callable[[Any, Any], Any]] = {
    "Lt": lambda a, b: a < b,
    "Le": lambda a, b: a <= b,
    "Gt": lambda a, b: a > b,
    "Ge": lambda a, b: a >= b,
    "Eq": lambda a, b: a == b,
    "Ne": lambda a, b: a != b,
}

OPERAND = r"(?:copy|move|const) [^,]*"
ARGUMENTS = rf"((?:{OPERAND}(?:, )?)*)"


def _table(rows: list[tuple[str, Callable[..., Any]]]) -> list[tuple[re.Pattern[str], Any]]:
    return [(re.compile(pattern), do) for pattern, do in rows]


LINES = _table(
    [
        (r"return", Way._return),
        (r"unreachable", Way._never),
        (r"goto -> (bb\d+)", Way._goto),
        (r"(?:StorageLive|StorageDead)\(_\d+\)|nop", Way._nothing),
        (r"switchInt\((.*?)\) -> \[(.*)\]", Way._switch),
        (r'assert\((!?)(.*?), ".*\) -> \[success: (bb\d+), .*\]', Way._assert),
        (r"drop\(_\d+\) -> \[return: (bb\d+), .*\]", Way._goto),
        (r"_\d+ = ((?:std|core)::(?:rt|panicking)::panic\w*)\(.*\) -> unwind \w+", Way._panic),
        (rf"(_\d+) = ([^(]\S.*?)\({ARGUMENTS}\) -> \[return: (bb\d+), .*\]", Way._call),
        (r"\(\*(_\d+)\)\[(_\d+)\] = (.*)", Way._set_element),
        (r"(_\d+) = ((?:(?! -> ).)*)", Way._set),
    ]
)

VALUES = _table(
    [
        (r"(Add|Sub|Mul|Div|Rem|Lt|Le|Gt|Ge|Eq|Ne)\((.*), (.*)\)", Way._computed),
        (r"PtrMetadata\((.*)\)", lambda way, _, of: way.operand(of).len),
        (r"Not\((.*)\)", Way._not),
        (r"discriminant\((_\d+)\)", Way._which),
        (r"&(?:mut )?(_\d+)", lambda way, _, of: Ref(of)),
        (
            r"&(?:mut |raw const |raw mut |raw const \(fake\) )?\(\*(_\d+)\)",
            lambda way, _, of: way._behind(of),
        ),
        (r"(?:std::ops::)?Range(|To|From)::<usize> \{ (.*) \}", Way._range),
        (r"(.*)", lambda way, _, operand: way.operand(operand)),
    ]
)

OPERANDS = _table(
    [
        (r"const (true|false)", lambda way, it: it == "true"),
        (r"const \(\)", lambda way: ()),
        (rf"const (\d+)_(?:{'|'.join(BITS)})", lambda way, it: int(it)),
        (r"(?:copy|move) (_\d+)", lambda way, it: way.state[it]),
        (r"(?:copy|move) \(\((_\d+) as Some\)\.0: .*\)", lambda way, it: way.state[it].value),
        (r"(?:copy|move) \(\*(_\d+)\)\[(_\d+)\]", Way._element),
        (r"(?:copy|move) \(\*(_\d+)\)", Way._behind),
    ]
)


TABLES = {"line": LINES, "value": VALUES, "operand": OPERANDS}


@functools.cache
def _read(table: str, text: str) -> tuple[Callable[..., Any], tuple[str, ...]]:
    """What to do for a piece of text, and with which parts of it."""
    for pattern, do in TABLES[table]:
        if found := pattern.fullmatch(text):
            return do, found.groups()
    raise Unsupported(f"`{text}`")


def _not(value: Any) -> Any:
    return (not value) if isinstance(value, bool) else z3.Not(value)


def _is(value: Any, case: int) -> Any:
    if isinstance(value, bool) or z3.is_bool(value):
        return value if case else _not(value)
    return value == case


class Numbers:
    """Numbers as they are. ``call`` runs another function."""

    def __init__(self, call: Callable[[str, list[Any]], Any]) -> None:
        self._call = call

    def choose(self, way: Way, condition: Any) -> bool:
        return bool(condition)

    def any(self, way: Way, type_: str) -> Any:
        raise Unsupported("an unknown among numbers")

    def load(self, way: Way, slice_: Slice, at: int, type_: str) -> Any:
        return slice_.items[slice_.start + at]

    def store(self, slice_: Slice, at: int, value: Any) -> None:
        slice_.items[slice_.start + at] = value

    def times(self, way: Way, a: int, b: int, bits: int) -> int:
        return a * b % 2**bits

    def divide(self, way: Way, a: int, b: int, type_: str) -> tuple[int, int]:
        return divmod(a, b)

    def call(self, way: Way, name: str, args: list[Any]) -> Any:
        return self._call(name, args)
