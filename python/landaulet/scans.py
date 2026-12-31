"""Where a function goes through a list by what Python itself brings along, as ``in`` does: no call of
a function written in Python tells of that."""

from __future__ import annotations

import builtins
import dis
import types
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

from .operands import LISTS, Operand, Stack, Unknown
from .values import PLAIN

_WHOLE = {name: getattr(builtins, name) for name in ("max", "min", "sorted", "sum")}


@dataclass(frozen=True)
class Scan:
    """An instruction that goes through a list."""

    how: str
    data: Operand
    # None if it goes through all of the list whatever it is given.
    wanted: Operand | None

    @property
    def inputs(self) -> list[str]:
        return [self.data.text, self.wanted.text if self.wanted else "_"]

    def passes(self, frame: types.FrameType) -> tuple[Sequence[Any], Any, int] | None:
        """The list, what is looked for in it and how many elements that takes. None if it is no list
        of plain values, or if it cannot be told."""
        try:
            data = self.data.get(frame)
            wanted = self.wanted.get(frame) if self.wanted else None
        except Unknown:
            return None
        if not _is_plain(data) or type(wanted) not in PLAIN:
            return None
        goes_on = self.wanted is None or self.how == "count" or wanted not in data
        return data, wanted, len(data) if goes_on else data.index(wanted) + 1


def _is_plain(data: Any) -> bool:
    return type(data) in LISTS and PLAIN.issuperset(map(type, data))


def scans_of(code: types.CodeType) -> dict[int, Scan]:
    """The instructions of a function that may go through a list, by where they are."""
    found: dict[int, Scan] = {}
    stack = Stack()
    for instruction in dis.get_instructions(code):
        operands = None if instruction.is_jump_target else stack.last_two()
        scan = _scan(instruction, *operands) if operands else None
        if scan is not None:
            found[instruction.offset] = scan
        stack.step(instruction)
    return found


def _scan(instruction: dis.Instruction, first: Operand, last: Operand) -> Scan | None:
    if instruction.opname == "CONTAINS_OP":
        return Scan("in", last, first)
    if instruction.opname == "CALL" and instruction.arg == 1:
        if first.of is not None and first.of[1] in ("index", "count"):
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
