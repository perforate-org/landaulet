"""Where a function goes through something in a loop of its own, which no call tells of."""

from __future__ import annotations

import dis
import types
from collections.abc import Iterator, Mapping
from dataclasses import dataclass, field
from typing import Any

from .operands import Operand, Stack, Unknown, local
from .source import Position

# An instruction of a loop that goes through something, and those that add to what has no name yet.
_START = "FOR_ITER"
_MAKES = ("LIST_APPEND", "SET_ADD", "MAP_ADD")
_GOES_ON = ("JUMP_FORWARD", "JUMP_BACKWARD", "JUMP_BACKWARD_NO_INTERRUPT")
_ENDS = frozenset({*_GOES_ON, "RETURN_VALUE", "RETURN_CONST", "RAISE_VARARGS", "RERAISE"})


def _untold(_: types.FrameType) -> Any:
    raise Unknown


_UNTOLD = Operand("each", _untold)


@dataclass(frozen=True)
class Loop:
    """A loop, by where it starts."""

    start: int
    # What it goes through. None if it only goes on for as long as something is so.
    through: Operand | None
    # The variables that it reads before it sets them.
    reads: tuple[str, ...]
    # Where it adds to a list, set or dictionary that has no name yet.
    makes: frozenset[int]
    # Where it is written.
    position: Position


@dataclass(frozen=True)
class Loops:
    """The loops of a function: by the place of an instruction, those that it is in, the outermost
    first."""

    around: Mapping[int, tuple[Loop, ...]] = field(default_factory=dict)


def loops_of(code: types.CodeType) -> Loops:
    instructions = list(dis.get_instructions(code))
    before = _before(code, instructions)
    around: dict[int, tuple[Loop, ...]] = {}
    given = code.co_varnames[:1] == (".0",)
    for start, through in _starts(instructions, local(".0") if given else _UNTOLD):
        body = _body(start, before)
        inside = [it for it in instructions if it.offset in body]
        makes = frozenset(it.offset for it in inside if it.opname in _MAKES)
        position = next(tuple(it.positions or ()) for it in inside if it.offset == start)
        loop = Loop(start, through, tuple(_reads(inside)), makes, position)
        for offset in body:
            around[offset] = (*around.get(offset, ()), loop)
    return Loops(around)


def _starts(
    instructions: list[dis.Instruction], through: Operand
) -> Iterator[tuple[int, Operand | None]]:
    """Where the loops start, and what each goes through: the first what is told, if it does not
    say. None for one that only has a condition."""
    again = {it.argval for it in instructions if it.opname.startswith("JUMP_BACKWARD")}
    stack = Stack()
    is_called = False
    for instruction in instructions:
        if instruction.opname == "GET_ITER":
            # One written in brackets says again that it goes through it, when it is not known.
            through = stack.last() or through
            is_called = False
        elif instruction.opname == "CALL":
            is_called = True
        elif instruction.offset in again and instruction.opname != _START:
            yield instruction.offset, None
        elif instruction.offset in again:
            # Since Python 3.14, `any` and `all` are loops through what the brackets in them give.
            yield from () if is_called else ((instruction.offset, through),)
            through = _UNTOLD
        stack.step(instruction)


def _before(code: types.CodeType, instructions: list[dis.Instruction]) -> dict[int, set[int]]:
    """From where each instruction may be reached."""
    before: dict[int, set[int]] = {it.offset: set() for it in instructions}
    for at, instruction in enumerate(instructions):
        if instruction.opcode in dis.hasjrel or instruction.opcode in dis.hasjabs:
            before[instruction.argval].add(instruction.offset)
        if instruction.opname not in _ENDS and at + 1 < len(instructions):
            before[instructions[at + 1].offset].add(instruction.offset)
    # There since Python 3.11, and what is observed needs a later one.
    for caught in getattr(dis.Bytecode(code), "exception_entries", ()):
        within = (it.offset for it in instructions if caught.start <= it.offset < caught.end)
        before[caught.target].update(within)
    return before


def _body(start: int, before: Mapping[int, set[int]]) -> set[int]:
    """The instructions from which a loop starts anew, wherever the compiler has put them."""
    body = {start}
    left = [it for it in before[start] if it > start]
    while left:
        offset = left.pop()
        if offset not in body:
            body.add(offset)
            left.extend(before[offset])
    return body


def _reads(body: list[dis.Instruction]) -> Iterator[str]:
    known: set[str] = set()
    for instruction in body:
        for name, is_read in _variables(instruction):
            if name not in known and is_read:
                yield name
            known.add(name)


def _variables(instruction: dis.Instruction) -> Iterator[tuple[str, bool]]:
    """The variables that an instruction reads or sets, and whether it reads them."""
    name = instruction.opname
    if not name.startswith(("LOAD_FAST", "STORE_FAST", "LOAD_DEREF", "STORE_DEREF", "LOAD_GLOBAL")):
        return
    names = instruction.argval if isinstance(instruction.argval, tuple) else (instruction.argval,)
    how = [name.startswith("LOAD")] * len(names)
    if name == "STORE_FAST_LOAD_FAST":
        how = [False, True]
    yield from zip(names, how)
