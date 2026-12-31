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
from collections.abc import Callable, Iterable, Iterator, Mapping
from typing import Any

from .counter import free_tool
from .scans import Scan, scans_of
from .values import FIXED, Enough, Missing, Values

# A function that calls more often than this is left with what was seen so far.
_MOST_CALLS = 100_000
# How many elements to look at in all where Python itself goes through a list.
_MOST_SCANNED = 5_000_000
# After as many values in a row that hold too much, an input is not looked at any more: a table
# only grows.
_TOO_LARGE = 50

# CO_GENERATOR, CO_COROUTINE and CO_ASYNC_GENERATOR: a call of one does nothing yet.
_LATER = 0x20 | 0x80 | 0x200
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

    def numbers(self, values: Values, inputs: Iterable[Any]) -> list[int | None]:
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
    return tuple(name for name in known if not isinstance(values[name], FIXED))


def _globals_of(code: types.CodeType) -> set[str]:
    named = {
        instruction.argval
        for instruction in dis.get_instructions(code)
        if instruction.opname in ("LOAD_GLOBAL", "STORE_GLOBAL", "DELETE_GLOBAL")
    }
    # What the functions written within it read is read by its call.
    inner = (it for it in code.co_consts if isinstance(it, types.CodeType))
    return named.union(*map(_globals_of, inner))


def _is_foreign(code: types.CodeType) -> bool:
    """Whether it is no function of the program's own."""
    path = os.path.realpath(code.co_filename)
    return path.startswith(_LIBRARIES) or code.co_filename[:1] == "<"


def _name_of(code: types.CodeType) -> str:
    return getattr(code, "co_qualname", code.co_name).replace(".<locals>", "")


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
        self._values = Values()
        self._functions: dict[types.CodeType, _Seen | None] = {}
        self._names: dict[str, int] = {}
        self._open: list[_Call] = []
        self._rows: list[list[Any]] = []
        self._steps = 0
        self._sees_all = True
        self._scans: dict[types.CodeType, dict[int, Scan]] = {}
        # The places where a list is gone through, by their names and inputs, and each time that was.
        self._scanning: dict[tuple[str, ...], int] = {}
        self._scan_rows: list[list[Any]] = []
        self._left_to_scan = _MOST_SCANNED
        self._thread = threading.get_ident()

    def _function(self, code: types.CodeType) -> _Seen | None:
        if code not in self._functions:
            # Called from what is told of the start of a call.
            self._functions[code] = self._new_function(code, sys._getframe(2))
        return self._functions[code]

    def _new_function(self, code: types.CodeType, frame: types.FrameType) -> _Seen | None:
        if code.co_flags & _LATER or _is_foreign(code):
            return None
        name = _name_of(code)
        if name in self._names:
            name = f"{name}:{code.co_firstlineno}"
        self._names[name] = len(self._names)
        return _Seen(self._names[name], name, code, frame)

    def _outside(self, call: _Call) -> Iterator[Any]:
        """The variables outside the function, as they are now."""
        local = call.frame.f_locals if call.function.free else {}
        for name in call.function.free:
            yield local.get(name, Missing)
        shared = call.frame.f_globals
        for name in call.function.shared:
            yield shared.get(name, Missing)

    def _numbers(self, call: _Call) -> list[int | None]:
        # The objects given: a parameter that the function sets anew is its own.
        return call.function.numbers(self._values, (*call.given, *self._outside(call)))

    def on_step(self, code: types.CodeType, offset: int) -> None:
        self._steps += 1
        scan = self._scans_of(code).get(offset)
        if scan is not None and threading.get_ident() == self._thread:
            self._scan(code, scan, sys._getframe(1))

    def _scans_of(self, code: types.CodeType) -> dict[int, Scan]:
        if code not in self._scans:
            self._scans[code] = {} if _is_foreign(code) else scans_of(code)
        return self._scans[code]

    def _scan(self, code: types.CodeType, scan: Scan, frame: types.FrameType) -> None:
        """Takes down that Python itself goes through a list, as if a function were called."""
        passed = scan.passes(frame) if self._left_to_scan > 0 else None
        if passed is None:
            return
        data, wanted, count = passed
        self._left_to_scan -= len(data)
        self._steps += count
        name = f"{_name_of(code)}, {scan.how} {scan.inputs[0]}"
        number = self._scanning.setdefault((name, *scan.inputs), len(self._scanning))
        given = [self._values.number(data), self._values.number(wanted) if scan.wanted else None]
        within = self._open[-1].row if self._open else None
        self._scan_rows.append([number, within, given, None, None, count])

    def on_start(self, code: types.CodeType, _offset: int) -> None:
        function = self._function(code)
        if function is None or threading.get_ident() != self._thread:
            return
        if len(self._rows) >= _MOST_CALLS:
            # Kept too: what is observed may catch it.
            self._sees_all = False
            raise Enough
        call = _Call()
        call.function, call.code, call.frame = function, code, sys._getframe(1)
        local = call.frame.f_locals
        call.given = [local.get(name, Missing) for name in function.given]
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
        told: list[dict[str, Any]] = [{"name": it.name, "inputs": it.inputs()} for it in functions]
        rows = self._rows
        if self._left_to_scan > 0:
            for name, *inputs in self._scanning:
                told.append({"name": name, "inputs": inputs, "fixed": [None, 1]})
            rows = rows + [[len(functions) + row[0], *row[1:]] for row in self._scan_rows]
        return {
            "functions": told,
            "calls": rows if self._sees_all else None,
            "held": self._values.held,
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
        except Enough:
            pass
        finally:
            monitoring.set_events(tool, 0)
            for event in callbacks:
                monitoring.register_callback(tool, event, None)
    return observer.seen()
