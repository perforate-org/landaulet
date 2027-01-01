"""Runs pieces of a function, on numbers or on z3 terms.

A piece goes from the entry of a function or the head of a loop to the next head or the end. What it
costs is a step for each head that it gets to, and what the functions it calls cost. A function pays
a step for being entered itself.
"""

from __future__ import annotations

import functools
import re
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field, replace
from typing import Any, Protocol

import z3

import library
from arithmetic import is_number, is_truth, negated
from calls import Call
from carried import Turn
from frames import Frame, after, given, sizes
from function import Function
from generics import put
from instances import meant
from kinds import Type, split
from making import Making
from memory import Memory
from values import Code, Made, Most, Number, Ref, Unsupported
from world import World


class Panic(Exception):
    """The program stops here."""


class Dead(Exception):
    """Nothing gets here."""


class Walked(World, Protocol):
    """What runs the functions that a piece calls."""

    def call(self, way: Way, function: Function, frame: Frame) -> Any: ...


@dataclass
class Way:
    """One way through a piece."""

    function: Function
    world: Walked
    memory: Memory
    steps: Number = 0
    # The functions called, with the sizes of what they are given.
    calls: list[tuple[str, Most]] = field(default_factory=list)
    # Where it goes: a head, or `None` at the end.
    to: str | None = None
    returns: bool = False
    # The values that are ready to be put into a text.
    shown: list[Any] = field(default_factory=list)

    def __post_init__(self) -> None:
        self.making = Making(self.memory)

    def choose(self, condition: Any) -> bool:
        return condition if isinstance(condition, bool) else self.world.choose(condition)

    def need(self, condition: Any) -> None:
        """Panics if it does not hold."""
        if not self.choose(condition):
            raise Panic

    def spend(self, steps: Number) -> None:
        self.steps = self.steps + steps

    def go(self, block: str) -> None:
        """Goes on to the next head or the end."""
        try:
            while self.to is None and not self.returns:
                following = self._block(block)
                if following in self.function.heads:
                    self.spend(1)
                    self.to = following
                    self.memory = Turn(self.memory, self.function.needed(following)).memory
                block = following
        except Panic:
            pass

    def after(self) -> Most:
        """The sizes where it went that a bound may speak of."""
        kept = [it for it in self.function.needed(self.to) if it in self.function.telling]
        return sizes(self.memory, kept)

    def _block(self, block: str) -> str:
        following = None
        for line in self.function.blocks[block]:
            following = self._line(line)
        if following is None and not self.returns:
            raise Unsupported(f"a block that ends with `{self.function.blocks[block][-1]}`")
        return following or block

    def _line(self, line: str) -> str | None:
        do, parts = _read(line)
        return do(self, *parts)

    def _return(self) -> None:
        self.returns = True

    def _goto(self, to: str) -> str:
        return to

    def _nothing(self) -> None:
        return None

    def _never(self) -> None:
        raise Dead

    def _stops(self) -> None:
        raise Panic

    def _switch(self, on: str, cases: str) -> str:
        value = self.making.operands.value(on)
        for case, to in re.findall(r"([\w-]+): (bb\d+)", cases):
            if case == "otherwise" or self.choose(self._is(value, int(case))):
                return to
        raise Dead

    def _is(self, value: Any, case: int) -> Any:
        if is_truth(value):
            return value if case else negated(value)
        if not is_number(value):
            return self.memory.new(Type("bool"))
        # One below 0 is written as the number that has the same bits.
        below = case - 2 ** case.bit_length()
        return (
            value in (case, below)
            if isinstance(value, int)
            else z3.Or(value == case, value == below)
        )

    def _assert(self, negates: str, on: str, to: str) -> str:
        value = self.making.operands.value(on)
        self.need(negated(value) if negates else value)
        return to

    def _drop(self, place: str, to: str) -> str:
        value, type_ = self.making.operands.typed(place)
        library.drop(self, type_, value)
        return to

    def _call(self, to: str, name: str, args: str, following: str) -> str:
        if name.startswith(("copy ", "move ")):
            value, type_ = self.making.operands.typed(name)
            if not isinstance(value, Code) and (type_.is_closure or "{" in type_.name):
                value = Code(type_)
            if not isinstance(value, Code):
                raise Unsupported("a call of a function that it is given")
            if value.type.is_closure:
                return self._closure(to, value, args, following)
            name = value.type.name[value.type.name.rindex("{") + 1 : -1]
        call = self._put(self.memory.program.call(name))
        given_ = [self._given(call, it) for it in split(args)]
        place = self.making.operands.place(to)
        type_ = place.steps[-1].type if place.steps else self.function.types[place.local]
        value = self.called(call, given_, type_)
        self.memory.write(self.making.operands.locate(place), value)
        return following

    def _put(self, call: Call) -> Call:
        """The call with what the parameters of this function stand for."""
        stands = self.memory.stands
        if not stands:
            return call
        given_ = tuple(put(it, stands) for it in call.given)
        return replace(call, of=call.of and put(call.of, stands), given=given_)

    def _closure(self, to: str, code: Code, args: str, following: str) -> str:
        """Calls a closure that holds nothing, which is known by a pointer."""
        function = self.memory.program.function_of(code.type)
        given_ = [self.making.operands.value(it) for it in split(args)]
        value = self.enter(function, [Made(), *given_])
        self.memory.write(self.making.operands.locate(self.making.operands.place(to)), value)
        return following

    def _given(self, call: Call, text: str) -> tuple[Any, Type]:
        """An argument. A function stands there by its name alone, and its type is that of the call."""
        named = [it for it in call.given if it.name.endswith(f"{{{text}}}")]
        return (Code(named[0]), named[0]) if named else self.making.operands.typed(text)

    def called(self, call: Call, args: list[tuple[Any, Type]], type_: Type) -> Any:
        """What a call returns."""
        function = self.memory.program.own(call, [of for _, of in args])
        if call.of and call.name in self.memory.program.variants(call.of):
            own = {(call.name, at): value for at, (value, _) in enumerate(args)}
            return Made("", own, call.name)
        if function is None:
            return library.call(self, call, args, type_)
        return self.enter(function, [it for it, _ in args], [*(of for _, of in args), type_])

    def enter(self, function: Function, args: list[Any], types: Sequence[Type] = ()) -> Any:
        """Calls a function of the program. Its types tell what its parameters stand for."""
        function = meant(self.memory.program, function, args, types)
        if self.memory.program.writes(function.returns):
            raise Unsupported(f"`{function.name}` returns something to write to")
        frame = given(self.memory, function, args)
        self.calls.append((function.name, sizes(frame.memory)))
        return self.world.call(self, function, frame)

    def spoil(self, frame: Frame) -> None:
        """Makes what a function could write to anything."""
        for cell, ref in frame.lent.items():
            value = after(self.memory, ref)
            frame.memory.values[cell] = value
            self.memory.write(ref, value)

    def _set(self, to: str, value: str) -> None:
        ref = self.making.operands.locate(self.making.operands.place(to))
        made = self.making.value(value, self._type(ref))
        self.memory.write(ref, made)

    def _type(self, ref: Ref) -> Type:
        return self.memory.type_at(ref)


_PLACE = r"(_\d+|\(.*?\)(?:\[[^\]]*\])?|_\d+\[[^\]]*\])"
_TO = r" -> \[return: (bb\d+), .*\]"

LINES: list[tuple[re.Pattern[str], Callable[..., Any]]] = [
    (re.compile(pattern, re.DOTALL), do)
    for pattern, do in [
        (r"return", Way._return),
        (r"unreachable", Way._never),
        (r"goto -> (bb\d+)", Way._goto),
        (r"(?:StorageLive|StorageDead|PlaceMention|FakeRead|Retag)\(.*\)|nop", Way._nothing),
        (r"switchInt\((.*?)\) -> \[(.*)\]", Way._switch),
        (r'assert\((!?)(.*?), ".*\) -> \[success: (bb\d+), .*\]', Way._assert),
        (rf"drop\((.*)\){_TO}", Way._drop),
        (rf"{_PLACE} = (.+?)\(((?:(?:copy|move|const|no_retag) .*)?)\){_TO}", Way._call),
        (r".* -> unwind \w+", Way._stops),
        (rf"{_PLACE} = (.*)", Way._set),
    ]
]


@functools.cache
def _read(line: str) -> tuple[Callable[..., Any], tuple[str, ...]]:
    """What to do for a statement, and with which parts of it."""
    for pattern, do in LINES:
        if found := pattern.fullmatch(line):
            return do, found.groups()
    raise Unsupported(f"`{line}`")
