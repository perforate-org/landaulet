"""What the calls within a measured function are given and return, seen from outside: nothing has to
be written in the functions."""

from __future__ import annotations

import dis
import os
import site
import sys
import sysconfig
import threading
import types
from array import array
from collections import deque
from collections.abc import Callable, Collection, Iterable, Iterator, Mapping
from typing import Any

from .counter import free_tool

# A function that calls more often than this is left with what was seen so far.
_MOST_CALLS = 100_000
# How much of one value is looked at. What a larger one holds is not told.
_MOST_WITHIN = 300
# How much is looked at in all.
_MOST_LOOKED_AT = 5_000_000
# How many plain values in a list, a set or a dictionary are as quick to look at as another value.
_AT_ONCE = 64
# After as many values in a row that hold too much, an input is not looked at any more: a table
# only grows.
_TOO_LARGE = 50

_PLAIN = frozenset({int, float, complex, str, bytes, bool, type(None), type(Ellipsis)})
# What a program does not change, as a rule, and what is no part of the state it is in.
_FIXED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, types.MethodType, type)
# CO_GENERATOR, CO_COROUTINE and CO_ASYNC_GENERATOR: a call of one does nothing yet.
_LATER = 0x20 | 0x80 | 0x200
# Py_TPFLAGS_HEAPTYPE, which every class written in Python has.
_IS_HEAP_TYPE = 1 << 9
_POINTER = tuple.__itemsize__
_LIBRARIES = tuple(
    os.path.join(os.path.realpath(path), "")
    for path in {
        sysconfig.get_path("stdlib"),
        sysconfig.get_path("platstdlib"),
        sysconfig.get_path("purelib"),
        sysconfig.get_path("platlib"),
        *site.getsitepackages(),
        os.path.dirname(__file__),
    }
)

# The number that stands for a result of None.
_NOTHING = 0


class _Missing:
    """Stands for a variable that is not set."""


class _Enough(BaseException):
    """There are too many calls to look at all of them."""


class _Unreadable(Exception):
    """A value does not show what it holds."""


class _Values:
    """A number for each value, the same for those that hold the same."""

    def __init__(self) -> None:
        self._numbers: dict[Any, int] = {(type(None), None): _NOTHING}
        # Objects told apart by where they lie, which nothing else may take over.
        self._kept: list[Any] = []
        self._left = _MOST_LOOKED_AT
        self._within = 0

    def number(self, value: Any) -> int | None:
        """None if the value does not show what it holds, or holds too much."""
        self._within = _MOST_WITHIN
        try:
            held = self._held(value, {})
        except (_Unreadable, RecursionError):
            return None
        return self._numbers.setdefault(held, len(self._numbers))

    def _held(self, value: Any, around: dict[int, int]) -> Any:
        """What a value holds, in a form that can be compared and hashed."""
        self._look_at(1)
        kind = type(value)
        if kind in _PLAIN:
            # With its type: 1 and True are equal.
            return (kind, value)
        if isinstance(value, _FIXED):
            self._kept.append(value)
            return ("at", id(value))
        if id(value) in around:
            return ("around", around[id(value)])
        around[id(value)] = len(around)
        held = self._parts(value, around)
        del around[id(value)]
        return (kind, held)

    def _look_at(self, much: int) -> None:
        self._within -= much
        self._left -= much
        if self._left < 0:
            raise _Enough
        if self._within < 0:
            raise _Unreadable

    def _parts(self, value: Any, around: dict[int, int]) -> Any:
        def each(values: Collection[Any]) -> tuple[Any, ...]:
            kinds = tuple(map(type, values))
            if _PLAIN.issuperset(kinds):
                self._look_at(len(kinds) // _AT_ONCE)
                return tuple(zip(kinds, values))
            return tuple(self._held(it, around) for it in values)

        if isinstance(value, (list, tuple, deque, array)):
            held: Any = each(value)
        elif isinstance(value, (set, frozenset)):
            held = frozenset(each(value))
        elif isinstance(value, dict):
            held = frozenset(zip(each(value.keys()), each(value.values())))
        elif isinstance(value, (bytearray, memoryview, range)):
            held = bytes(value) if not isinstance(value, range) else repr(value)
        else:
            return tuple(self._attributes(value, around))
        attributes = getattr(value, "__dict__", None)
        return (held, self._held(attributes, around)) if attributes else held

    def _attributes(self, value: Any, around: dict[int, int]) -> Iterator[Any]:
        kind = type(value)
        slots = [
            slot
            for part in kind.__mro__
            for slot, it in vars(part).items()
            if isinstance(it, types.MemberDescriptorType)
        ]
        held = {slot: getattr(value, slot) for slot in slots if hasattr(value, slot)}
        # An object of a class written in Python has room for its slots, its attributes and what
        # refers to it weakly. In any more there is what only C can read, as in any other class.
        room = object.__basicsize__ + (len(slots) + 2) * _POINTER
        if not kind.__flags__ & _IS_HEAP_TYPE or kind.__basicsize__ > room:
            raise _Unreadable
        if not hasattr(value, "__dict__") and not slots:
            raise _Unreadable
        held.update(getattr(value, "__dict__", {}))
        for name in sorted(held):
            yield (name, self._held(held[name], around))


class _Seen:
    """A function whose calls are looked at."""

    def __init__(self, number: int, name: str, code: types.CodeType, frame: Any) -> None:
        self.number = number
        self.name = name
        count = code.co_argcount + code.co_kwonlyargcount
        count += bool(code.co_flags & 0x04) + bool(code.co_flags & 0x08)
        self.given = code.co_varnames[:count]
        self.free = _changing(code.co_freevars, frame.f_locals)
        self.shared = _changing(sorted(_globals_of(code)), frame.f_globals)
        self._too_large = [0] * len(self.inputs())

    def inputs(self) -> list[str]:
        return [*self.given, *self.free, *self.shared]

    def numbers(self, values: _Values, inputs: Iterable[Any]) -> list[int | None]:
        numbers = []
        for at, value in enumerate(inputs):
            is_looked_at = self._too_large[at] < _TOO_LARGE
            number = values.number(value) if is_looked_at else None
            self._too_large[at] = self._too_large[at] + 1 if number is None else 0
            numbers.append(number)
        return numbers


def _changing(names: Iterable[str], values: Mapping[str, Any]) -> tuple[str, ...]:
    """The variables that are no function, class or module, and not built in."""
    known = (name for name in names if name in values)
    return tuple(name for name in known if not isinstance(values[name], _FIXED))


def _globals_of(code: types.CodeType) -> set[str]:
    named = {
        instruction.argval
        for instruction in dis.get_instructions(code)
        if instruction.opname in ("LOAD_GLOBAL", "STORE_GLOBAL", "DELETE_GLOBAL")
    }
    # What the functions written within it read is read by its call.
    inner = (it for it in code.co_consts if isinstance(it, types.CodeType))
    return named.union(*map(_globals_of, inner))


class _Call:
    __slots__ = ("before", "code", "frame", "from_step", "function", "given", "row")

    function: _Seen
    code: types.CodeType
    frame: types.FrameType
    given: list[Any]
    before: list[int | None]
    row: int
    from_step: int


class _Observer:
    def __init__(self) -> None:
        self._values = _Values()
        self._functions: dict[types.CodeType, _Seen | None] = {}
        self._names: dict[str, int] = {}
        self._open: list[_Call] = []
        self._rows: list[list[Any]] = []
        self._steps = 0
        self._sees_all = True
        self._thread = threading.get_ident()

    def _function(self, code: types.CodeType) -> _Seen | None:
        if code not in self._functions:
            # Called from what is told of the start of a call.
            self._functions[code] = self._new_function(code, sys._getframe(2))
        return self._functions[code]

    def _new_function(self, code: types.CodeType, frame: types.FrameType) -> _Seen | None:
        path = os.path.realpath(code.co_filename)
        if code.co_flags & _LATER or path.startswith(_LIBRARIES) or code.co_filename[:1] == "<":
            return None
        name = getattr(code, "co_qualname", code.co_name).replace(".<locals>", "")
        if name in self._names:
            name = f"{name}:{code.co_firstlineno}"
        self._names[name] = len(self._names)
        return _Seen(self._names[name], name, code, frame)

    def _outside(self, call: _Call) -> Iterator[Any]:
        """The variables outside the function, as they are now."""
        local = call.frame.f_locals if call.function.free else {}
        for name in call.function.free:
            yield local.get(name, _Missing)
        shared = call.frame.f_globals
        for name in call.function.shared:
            yield shared.get(name, _Missing)

    def _numbers(self, call: _Call) -> list[int | None]:
        # The objects given: a parameter that the function sets anew is its own.
        return call.function.numbers(self._values, (*call.given, *self._outside(call)))

    def on_step(self, _code: types.CodeType, _offset: int) -> None:
        self._steps += 1

    def on_start(self, code: types.CodeType, _offset: int) -> None:
        function = self._function(code)
        if function is None or threading.get_ident() != self._thread:
            return
        if len(self._rows) >= _MOST_CALLS:
            # Kept too: what is observed may catch it.
            self._sees_all = False
            raise _Enough
        call = _Call()
        call.function, call.code, call.frame = function, code, sys._getframe(1)
        local = call.frame.f_locals
        call.given = [local.get(name, _Missing) for name in function.given]
        call.before = self._numbers(call)
        within = self._open[-1].row if self._open else None
        call.row, call.from_step = len(self._rows), self._steps
        self._rows.append([function.number, within, call.before, None, None, 0])
        self._open.append(call)

    def on_return(self, code: types.CodeType, _offset: int, result: Any) -> None:
        self._end(code, lambda: self._values.number(result))

    def on_unwind(self, code: types.CodeType, _offset: int, error: BaseException) -> None:
        self._end(code, lambda: self._values.number(("raised", type(error))))

    def _end(self, code: types.CodeType, result: Callable[[], int | None]) -> None:
        if threading.get_ident() != self._thread:
            return
        if not self._open or self._open[-1].code is not code:
            return
        call = self._open.pop()
        self._rows[call.row][3:] = [
            result(),
            _changed(call.before, self._numbers(call)),
            self._steps - call.from_step,
        ]

    def seen(self) -> dict[str, Any]:
        functions = [it for it in self._functions.values() if it is not None]
        return {
            "functions": [{"name": it.name, "inputs": it.inputs()} for it in functions],
            "calls": self._rows if self._sees_all else None,
        }


def _changed(before: list[int | None], after: list[int | None]) -> bool | None:
    """Whether something the call was given, or could reach, holds something else. None if that
    cannot be told."""
    pairs = list(zip(before, after))
    if any(None not in pair and pair[0] != pair[1] for pair in pairs):
        return True
    return None if any(None in pair for pair in pairs) else False


def observe(ready: Callable[[], None], action: Callable[[], None]) -> Mapping[str, Any]:
    """The calls that ``action`` makes, after ``ready``, as the protocol tells them."""
    monitoring = getattr(sys, "monitoring", None)
    if monitoring is None:
        raise RuntimeError("sys.monitoring requires Python 3.12 or later")
    events = monitoring.events
    observer = _Observer()
    callbacks = {
        events.INSTRUCTION: observer.on_step,
        events.PY_START: observer.on_start,
        events.PY_RETURN: observer.on_return,
        events.PY_UNWIND: observer.on_unwind,
    }
    ready()
    with free_tool(monitoring) as tool:
        for event, callback in callbacks.items():
            monitoring.register_callback(tool, event, callback)
        try:
            monitoring.set_events(tool, sum(callbacks))
            action()
        except _Enough:
            pass
        finally:
            monitoring.set_events(tool, 0)
            for event in callbacks:
                monitoring.register_callback(tool, event, None)
    return observer.seen()
