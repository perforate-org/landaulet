"""What an instruction of a function works on, told from the instructions right before it."""

from __future__ import annotations

import builtins
import dis
import operator
import types
from collections import deque
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

LISTS = (list, tuple, deque)

_NUMBERS = (int, float)
_COMPUTED = {"+": operator.add, "-": operator.sub, "*": operator.mul}
# What goes through the same elements as what it is called on.
_VIEWS = ("items", "keys", "values")
# They neither put anything on the stack that matters here nor take anything from it.
_IDLE = frozenset({"PUSH_NULL", "CACHE", "EXTENDED_ARG", "PRECALL"})


_Get = Callable[[types.FrameType], Any]


class Unknown(Exception):
    """What a value is cannot be told without running code of the program."""


@dataclass(frozen=True)
class Operand:
    """How a value is written, and how to get it from the frame."""

    text: str
    get: _Get
    # What it is an attribute of, and its name there.
    of: tuple[Operand, str] | None = None


class Stack:
    """What is known to lie on top of the stack."""

    def __init__(self) -> None:
        self._top: list[Operand] = []

    def last(self) -> Operand | None:
        return self._top[-1] if self._top else None

    def last_two(self) -> tuple[Operand, Operand] | None:
        return (self._top[-2], self._top[-1]) if len(self._top) > 1 else None

    def step(self, instruction: dis.Instruction) -> None:
        """Goes on by an instruction. After one that is not known here, nothing is known."""
        if instruction.is_jump_target:
            self._top.clear()
        load = _LOADS.get(instruction.opname)
        if load is not None:
            load(self._top, instruction)
        elif instruction.opname not in _IDLE:
            self._top.clear()


def local(name: str) -> Operand:
    """A variable of the function, or one outside that it can set."""

    def get(frame: types.FrameType) -> Any:
        try:
            return frame.f_locals[name]
        except KeyError:
            raise Unknown from None

    return Operand(name, get)


def _load_local(top: list[Operand], instruction: dis.Instruction) -> None:
    names = instruction.argval
    top.extend(map(local, names if isinstance(names, tuple) else (names,)))


def _store_and_load(top: list[Operand], instruction: dis.Instruction) -> None:
    top[:] = [local(instruction.argval[1])]


def _load_constant(top: list[Operand], instruction: dis.Instruction) -> None:
    value = instruction.argval
    # Since Python 3.14 a part of a list whose ends are known is one too.
    is_part = isinstance(value, slice) and value.step is None
    written = _ends(repr(value.start), repr(value.stop)) if is_part else repr(value)
    top.append(Operand(written, lambda _: value))


def _ends(start: str, end: str) -> str:
    return ":".join("" if it == "None" else it for it in (start, end))


def _load_global(top: list[Operand], instruction: dis.Instruction) -> None:
    name = instruction.argval

    def get(frame: types.FrameType) -> Any:
        for names in (frame.f_globals, frame.f_builtins):
            if name in names:
                return names[name]
        raise Unknown

    top.append(Operand(name, get))


def _load_attribute(top: list[Operand], instruction: dis.Instruction) -> None:
    if top:
        of, name = top.pop(), instruction.argval
        top.append(
            Operand(f"{of.text}.{name}", lambda frame: _attribute(of.get(frame), name), (of, name))
        )


def _attribute(value: Any, name: str) -> Any:
    """The attribute if it is one that the object holds: any other may run code."""
    if type(value).__getattribute__ is object.__getattribute__:
        held = getattr(value, "__dict__", {})
        if name in held:
            return held[name]
        slot = getattr(type(value), name, None)
        if isinstance(slot, types.MemberDescriptorType) and hasattr(value, name):
            return slot.__get__(value)
    raise Unknown


def _load_element(top: list[Operand], _: dis.Instruction) -> None:
    def element(values: Any, at: Any) -> Any:
        if type(values) in LISTS and type(at) is int and -len(values) <= at < len(values):
            return values[at]
        if type(values) in (list, tuple) and type(at) is slice:
            return values[at]
        raise Unknown

    _combine(top, element, "{}[{}]")


def _load_computed(top: list[Operand], instruction: dis.Instruction) -> None:
    how = instruction.argrepr
    compute = _COMPUTED.get(how)

    def computed(one: Any, other: Any) -> Any:
        if compute is not None and type(one) in _NUMBERS and type(other) in _NUMBERS:
            return compute(one, other)
        raise Unknown

    if how == "[]":
        _load_element(top, instruction)
    else:
        _combine(top, computed, f"{{}} {how} {{}}")


def _load_slice(top: list[Operand], _: dis.Instruction) -> None:
    if len(top) < 3:
        top.clear()
        return
    of, start, end = top[-3:]

    def get(frame: types.FrameType) -> Any:
        values, ends = of.get(frame), (start.get(frame), end.get(frame))
        if type(values) in (list, tuple) and all(type(it) in (int, type(None)) for it in ends):
            return values[slice(*ends)]
        raise Unknown

    top[-3:] = [Operand(f"{of.text}[{_ends(start.text, end.text)}]", get)]


def _load_called(top: list[Operand], instruction: dis.Instruction) -> None:
    count = instruction.arg or 0
    if len(top) <= count:
        top.clear()
        return
    at = len(top) - count - 1
    called, *given = top[at:]
    top[at:] = [_called(called, given)]


def _called(called: Operand, given: list[Operand]) -> Operand:
    """What a call returns, if all that matters of it is told by what it is given."""
    if called.of and called.of[1] in _VIEWS and not given:
        return _viewed(called.of[0])
    written = f"{called.text}({', '.join(it.text for it in given)})"
    view = _BUILT_IN.get(called.text)
    if view is None:
        return Operand(written, _unknown)

    def get(frame: types.FrameType) -> Any:
        if called.get(frame) is not getattr(builtins, called.text):
            raise Unknown
        return view([it.get for it in given], frame)

    return Operand(given[0].text if len(given) == 1 and view is _first else written, get)


def _unknown(_: types.FrameType) -> Any:
    raise Unknown


def _first(given: list[_Get], frame: types.FrameType) -> Any:
    if not given:
        raise Unknown
    return given[0](frame)


def _all(given: list[_Get], frame: types.FrameType) -> Any:
    return tuple(get(frame) for get in given)


def _nothing(_given: list[_Get], _frame: types.FrameType) -> Any:
    """Numbers one after the other hold nothing that would have to be read."""
    return None


def _viewed(of: Operand) -> Operand:
    def get(frame: types.FrameType) -> Any:
        value = of.get(frame)
        if type(value) is dict:
            return value
        raise Unknown

    return Operand(of.text, get)


def _combine(top: list[Operand], how: Callable[[Any, Any], Any], text: str) -> None:
    """Puts what comes of the last two in their place."""
    if len(top) < 2:
        top.clear()
        return
    second, first = top.pop(), top.pop()
    written = text.format(first.text, second.text)
    top.append(Operand(written, lambda frame: how(first.get(frame), second.get(frame))))


# By name, as some are only in some versions of Python.
_LOADS: dict[str, Callable[[list[Operand], dis.Instruction], None]] = {
    "LOAD_FAST": _load_local,
    "LOAD_FAST_BORROW": _load_local,
    "LOAD_FAST_CHECK": _load_local,
    "LOAD_FAST_LOAD_FAST": _load_local,
    "LOAD_FAST_BORROW_LOAD_FAST_BORROW": _load_local,
    "LOAD_DEREF": _load_local,
    "STORE_FAST_LOAD_FAST": _store_and_load,
    "LOAD_CONST": _load_constant,
    "LOAD_SMALL_INT": _load_constant,
    "LOAD_GLOBAL": _load_global,
    "LOAD_ATTR": _load_attribute,
    "BINARY_SLICE": _load_slice,
    "BINARY_SUBSCR": _load_element,
    "BINARY_OP": _load_computed,
    "CALL": _load_called,
}

# What there is to go through in what a function of Python itself returns.
_BUILT_IN: dict[str, Callable[[list[_Get], types.FrameType], Any]] = {
    "enumerate": _first,
    "iter": _first,
    "range": _nothing,
    "reversed": _first,
    "zip": _all,
}
