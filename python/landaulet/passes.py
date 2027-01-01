"""Each time a list is gone through without a function being called for it, told as if one were."""

from __future__ import annotations

import dis
import types
from collections.abc import Callable
from typing import Any

from .asks import Ask, asked
from .given import is_variable, through, value_of
from .loops import Loop, Loops, loops_of
from .operands import Unknown
from .scans import Scan, scans_of
from .uses import Use, uses
from .values import Values

# How many elements to look at in all.
_MOST_SCANNED = 5_000_000
# How many loops and the like to tell of.
_MOST_PASSES = 100_000

# Stands for an input that is another each time: to go through the same for the same is no less work.
_EACH = "_"

Row = list[Any]


class _Running:
    """A loop that has started."""

    __slots__ = ("from_step", "loop", "made", "row", "to_step")

    def __init__(self, loop: Loop, row: Row, step: int) -> None:
        self.loop, self.row = loop, row
        self.from_step = self.to_step = step
        self.made = 0

    def goes_on(self, offset: int, step: int) -> None:
        self.to_step = step
        self.made += offset in self.loop.makes


class _Site:
    """The instructions of a function that go through something."""

    def __init__(self, code: types.CodeType | None) -> None:
        self.scans: dict[int, Scan] = scans_of(code) if code else {}
        self.around = (loops_of(code) if code else Loops()).around


class Passes:
    """What is gone through, by which instructions, and how many it took."""

    def __init__(self, values: Values, name_of: Callable[[types.CodeType], str | None]) -> None:
        self._values = values
        # None for a function that is no part of the program.
        self._name_of = name_of
        self._sites: dict[types.CodeType, _Site] = {}
        # By their names and inputs.
        self._functions: dict[tuple[str, ...], int] = {}
        # How each uses its inputs, where that is known.
        self._uses: list[list[Use] | None] = []
        # What each asks of its data, where that is known.
        self._asks: list[Ask | None] = []
        self._inputs_of: dict[tuple[types.CodeType, int], tuple[str, ...]] = {}
        self._named: dict[str, tuple[types.CodeType, int]] = {}
        self._rows: list[Row] = []
        self._running: dict[int, list[_Running]] = {}
        # What each loop was given last.
        self._before: dict[int, list[int | None]] = {}
        self._left = _MOST_SCANNED

    def step(self, frame: types.FrameType, offset: int, steps: int, within: int | None) -> int:
        """Told of each instruction, and how many there were. How many more this one stands for."""
        code = frame.f_code
        site = self._sites.get(code)
        if site is None:
            named = self._name_of(code)
            site = self._sites[code] = _Site(code if named else None)
        around = site.around.get(offset, ())
        if around or (self._running and id(frame) in self._running):
            self._loop(frame, offset, around, steps, within)
        scan = site.scans.get(offset)
        return self._scan(frame, scan, within) if scan is not None else 0

    def _loop(
        self,
        frame: types.FrameType,
        offset: int,
        around: tuple[Loop, ...],
        steps: int,
        within: int | None,
    ) -> None:
        running = self._running.setdefault(id(frame), [])
        while running and running[-1].loop not in around:
            self._end(running.pop())
        for loop in around[len(running) :]:
            running.append(_Running(loop, self._start(frame, loop, within), steps))
        for it in running:
            it.goes_on(offset, steps)
        if not running:
            del self._running[id(frame)]

    def left(self, frame: types.FrameType) -> None:
        """Told when a function returns."""
        for running in self._running.pop(id(frame), ()):
            self._end(running)

    def _end(self, running: _Running) -> None:
        row = running.row
        function, _, given, *_ = row
        row[5] = running.to_step - running.from_step
        if function is None or not running.loop.makes:
            return
        *known, _ = given
        before = self._before.get(function)
        self._before[function] = known
        if None not in known:
            is_of_other = before is not None and before[1:] == known[1:]
            of = (function, *known)
            row[3] = self._values.made(of, running.made, known[0] if is_of_other else None)

    def _start(self, frame: types.FrameType, loop: Loop, within: int | None) -> Row:
        row: Row = [None, within, [], None, None, 0]
        if self._left <= 0 or len(self._rows) >= _MOST_PASSES:
            self._left = 0
            return row
        data, name = through(frame, loop)
        site = (frame.f_code, loop.start)
        if site not in self._inputs_of:
            known = (it for it in loop.reads if it != name and is_variable(frame, it))
            self._inputs_of[site] = (name, *known)
        name, *read = self._inputs_of[site]
        what = name if loop.through is None else f"for {name}"
        given = [data, *(value_of(frame, it) for it in read), Unknown]
        inputs = (name, *read, _EACH)
        path = frame.f_code.co_filename

        def used() -> tuple[list[Use] | None, Ask | None]:
            found = uses(path, loop.position, inputs[:-1])
            ask = asked(path, loop.position)
            if found and ask:
                # That of them is taken which is asked for, whatever came before.
                found = [Use.FREE if it in ask.kept else use for it, use in zip(inputs, found)]
            return found and [*found, Use.FREE], ask

        self._tell(row, (self._name_in(frame, loop, what), *inputs), given, used)
        return row

    def _name_in(self, frame: types.FrameType, loop: Loop, what: str) -> str:
        """The name of a loop, with its line if another in the function has the same without."""
        name = f"{self._name_of(frame.f_code)}, {what}"
        site = (frame.f_code, loop.start)
        if self._named.setdefault(name, site) == site:
            return name
        line = max(line or 0 for at, line in dis.findlinestarts(site[0]) if at <= site[1])
        return f"{name}:{line}"

    def _scan(self, frame: types.FrameType, scan: Scan, within: int | None) -> int:
        """Takes down that Python itself goes through a list."""
        passed = scan.passes(frame) if self._left > 0 else None
        if passed is None:
            return 0
        data, wanted, count = passed
        name = f"{self._name_of(frame.f_code)}, {scan.how} {scan.data.text}"
        inputs = (scan.data.text, scan.wanted.text if scan.wanted else _EACH)
        given = [data, wanted if scan.wanted else Unknown]
        use = Use.EQUAL if scan.wanted else Use.FREE
        row: Row = [None, within, [], None, None, count]
        self._tell(row, (name, *inputs), given, lambda: ([Use.FREE, use], None))
        return count

    def _tell(
        self,
        row: Row,
        function: tuple[str, ...],
        given: list[Any],
        used: Callable[[], tuple[list[Use] | None, Ask | None]],
    ) -> None:
        """Adds a row for a function, by its name and those of its inputs."""
        if function not in self._functions:
            self._functions[function] = len(self._functions)
            use, ask = used()
            self._uses.append(use)
            self._asks.append(ask)
        row[0] = self._functions[function]
        for at, value in enumerate(given):
            number = None if value is Unknown else self._values.number(value, (function, at))
            self._left -= self._values.held.get(number, 1) if number is not None else 1
            row[2].append(number)
        self._rows.append(row)

    def seen(self, after: int) -> tuple[list[dict[str, Any]], list[Row]]:
        """The functions and the calls of them, numbered after as many others."""
        for frame in list(self._running):
            for running in self._running.pop(frame):
                self._end(running)
        if self._left <= 0:
            return [], []
        functions = [
            {
                "name": name,
                "inputs": inputs,
                "fixed": [None] * (len(inputs) - 1) + [1],
                "uses": use and [it.name.lower() for it in use],
                "asks": ask and ask.told(),
            }
            for (name, *inputs), use, ask in zip(self._functions, self._uses, self._asks)
        ]
        return functions, [[after + row[0], *row[1:]] for row in self._rows]
