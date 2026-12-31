"""Where a function goes through a list by what Python itself brings along, as ``in`` does: no call of
a function written in Python tells of that."""

from __future__ import annotations

import builtins
import dis
import types
from collections.abc import Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from .operands import LISTS, Operand, Stack, Unknown
from .values import PLAIN

if TYPE_CHECKING:
    from typing import TypeGuard

_WHOLE = {name: getattr(builtins, name) for name in ("max", "min", "sorted", "sum")}
# Methods that go through all until they find what they are given.
_SEARCHES = ("count", "find", "index", "remove")
_OF_LISTS = (*_WHOLE, "count", "in", "index", "remove", "sort")
# How many letters are as quick to go through as an element of a list.
_AT_ONCE = 16


@dataclass(frozen=True)
class Scan:
    """An instruction that goes through a list."""

    how: str
    data: Operand
    # None if it goes through all of the list whatever it is given.
    wanted: Operand | None

    def passes(self, frame: types.FrameType) -> tuple[Sequence[Any], Any, int] | None:
        """The list, what is looked for in it and how many elements that takes. None if it is no list
        of plain values, or if it cannot be told."""
        try:
            data: Any = self.data.get(frame)
            wanted = self.wanted.get(frame) if self.wanted else None
        except Unknown:
            return None
        if type(data) in (str, bytes) and type(wanted) is type(data):
            return data, wanted, self._letters(data, wanted) // _AT_ONCE + 1
        if not _is_plain(data) or type(wanted) not in PLAIN or self.how not in _OF_LISTS:
            return None
        goes_on = self.wanted is None or self.how == "count" or wanted not in data
        return data, wanted, len(data) if goes_on else data.index(wanted) + 1

    def _letters(self, data: Any, wanted: Any) -> int:
        at = -1 if self.how == "count" else data.find(wanted)
        return len(data) if at < 0 else at + len(wanted)


def _is_plain(data: Any) -> TypeGuard[Sequence[Any]]:
    return type(data) in LISTS and PLAIN.issuperset(map(type, data))


def scans_of(code: types.CodeType) -> dict[int, Scan]:
    """The instructions of a function that may go through a list, by where they are."""
    found: dict[int, Scan] = {}
    stack = Stack()
    for instruction in dis.get_instructions(code):
        scan = None if instruction.is_jump_target else _scan(instruction, stack)
        if scan is not None:
            found[instruction.offset] = scan
        stack.step(instruction)
    return found


def _scan(instruction: dis.Instruction, stack: Stack) -> Scan | None:
    last = stack.last()
    if instruction.opname == "CALL" and instruction.arg == 0:
        of = last.of if last is not None else None
        return Scan("sort", of[0], None) if of is not None and of[1] == "sort" else None
    operands = stack.last_two()
    return _scan_of(instruction, *operands) if operands else None


def _scan_of(instruction: dis.Instruction, first: Operand, last: Operand) -> Scan | None:
    if instruction.opname == "CONTAINS_OP":
        return Scan("in", last, first)
    if instruction.opname == "CALL" and instruction.arg == 1:
        if first.of is not None and first.of[1] in _SEARCHES:
            return Scan(first.of[1], first.of[0], last)
        if first.text in _WHOLE:
            return Scan(first.text, _built_in(first, last), None)
    return None


def _built_in(function: Operand, data: Operand) -> Operand:
    """The data, if the function is the one that Python brings along."""

    def get(frame: types.FrameType) -> Any:
        if function.get(frame) is not _WHOLE[function.text]:
            raise Unknown
        return data.get(frame)

    return Operand(data.text, get)
