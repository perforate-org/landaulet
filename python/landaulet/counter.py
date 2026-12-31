"""Deterministic Python bytecode counter, domain metric recording, ghost mode, and tracemalloc."""

from __future__ import annotations

import os
import sys
import tracemalloc
from collections.abc import Callable, Hashable, Iterator
from contextlib import AbstractContextManager, contextmanager
from types import FrameType
from typing import Any

_active_metrics: dict[str, int] | None = None
# Whether each state asked for another in any of its calls: one that then asks for none only looked
# its result up.
_asks: dict[Hashable, bool] = {}
# The calls for a state that the function is in, the innermost last.
_open_calls: list[_Call] = []
# Where each is in the list, by its frame.
_open_frames: dict[FrameType, int] = {}
# The nodes that the search is in, the innermost last: whether each led to a result yet.
_open_nodes: list[bool] = []
_GHOST_DISABLED = (not __debug__) or os.environ.get("LANDAULET_GHOST") == "1"


def counter_name() -> str | None:
    """Name of the built-in self-counting backend on this Python version, if available."""
    return "sys.monitoring" if hasattr(sys, "monitoring") else None


def is_counting() -> bool:
    """Returns True while executing inside a ``driver count`` run (False in ghost / ``-O`` mode)."""
    return (not _GHOST_DISABLED) and (_active_metrics is not None)


def ghost(action: Callable[[], None]) -> None:
    """Runs measurement-only ("ghost") code solely during ``driver count``.

    Skipped with zero callback evaluation in normal runs, ``python -O``, or ``LANDAULET_GHOST=1``.
    """
    if is_counting():
        action()


def record(metric: str, value: int) -> None:
    """Accumulates a deterministic domain metric (e.g. ``message_bytes``, ``queries``, ``space``).

    Values are summed across rounds during ``driver count`` and ignored during normal runs.
    """
    if is_counting() and _active_metrics is not None:
        _active_metrics[metric] = _active_metrics.get(metric, 0) + int(value)


def state(*key: Hashable) -> None:
    """Says that the function got to the state ``key`` of the problem it solves: what a call of a
    recursion is given, as ``state(i, j)``.

    ``landaulet measure --backend driver`` sets how often a state is solved (``solved``) against how
    many different ones there are (``states``), and says so where the same is solved again and
    again. A call that asks for no other state, where the same state did before, has only looked up
    a result kept and is not one that solves it. All are counted as ``calls``.

    Say it first thing in the call, before a result kept is looked up. Leave out of the key what
    does not change the result. Each call that is measured starts without any states.
    """
    if not is_counting():
        return
    record("calls", 1)
    if key not in _asks:
        _asks[key] = False
        record("states", 1)
    frame = sys._getframe(1)
    caller = _calling(frame)
    if caller is not None:
        _asks[caller.key] = True
        caller.solve()
    call = _Call(key, frame)
    if not _asks[key]:
        call.solve()
    _open_frames[frame] = len(_open_calls)
    _open_calls.append(call)


class _Call:
    """A call for a state."""

    def __init__(self, key: Hashable, frame: FrameType) -> None:
        self.key = key
        self.frame = frame
        self._is_counted = False

    def solve(self) -> None:
        """Counts it, once, as one that solves its state."""
        if not self._is_counted:
            self._is_counted = True
            record("solved", 1)


def _calling(frame: FrameType) -> _Call | None:
    """The innermost call for a state around that of ``frame``. Those within it have ended."""
    outer = frame.f_back
    while outer is not None and outer not in _open_frames:
        outer = outer.f_back
    still_open = 0 if outer is None else _open_frames[outer] + 1
    while len(_open_calls) > still_open:
        del _open_frames[_open_calls.pop().frame]
    return _open_calls[-1] if _open_calls else None


def _forget_states() -> None:
    _asks.clear()
    _open_calls.clear()
    _open_frames.clear()


class _Node:
    def __init__(self) -> None:
        self._is_counted = is_counting()

    def __enter__(self) -> None:
        if self._is_counted:
            _open_nodes.append(False)
            record("nodes", 1)
            # Told also if none does.
            record("live", 0)

    def __exit__(self, *_error: object) -> None:
        if self._is_counted and _open_nodes and _open_nodes.pop():
            record("live", 1)
            useful()


def node() -> AbstractContextManager[None]:
    """A node of a search: ``with node():`` around all that the call of the recursion does. Where
    there is a result, say ``useful()``.

    ``landaulet measure --backend driver`` sets how many nodes there are (``nodes``) against how
    many led to a result (``live``), themselves or by a node within: only the others can be pruned.
    """
    return _Node()


def useful() -> None:
    """Says that the search found a result, as a solution or a better one than before, in the
    innermost ``node()``."""
    if _open_nodes:
        _open_nodes[-1] = True


def each_alone(call: Callable[..., Any]) -> Callable[..., Any]:
    """``call``, each time started without any states or open nodes."""

    def alone(*arguments: Any) -> None:
        _forget_states()
        _open_nodes.clear()
        call(*arguments)

    return alone


@contextmanager
def track_memory(metric: str = "space") -> Iterator[None]:
    """Measures peak Python heap bytes allocated within the block via ``tracemalloc`` and records
    them under ``metric`` (default ``"space"``)."""
    if not is_counting():
        yield
        return
    was_tracing = tracemalloc.is_tracing()
    if not was_tracing:
        tracemalloc.start()
    tracemalloc.reset_peak()
    try:
        yield
    finally:
        _, peak = tracemalloc.get_traced_memory()
        if not was_tracing:
            tracemalloc.stop()
        record(metric, peak)


class TooLong(BaseException):
    """What is counted takes more steps than it may."""


def count_run(
    action: Callable[[], None], most: int | None = None
) -> tuple[int, dict[str, int]]:
    """Runs ``action`` and returns ``(bytecode_instructions, recorded_metrics)``.

    Raises ``TooLong`` after ``most`` instructions."""
    global _active_metrics
    monitoring = getattr(sys, "monitoring", None)
    if monitoring is None:
        raise RuntimeError("sys.monitoring requires Python 3.12 or later")
    count = 0
    collected: dict[str, int] = {}
    previous = _active_metrics
    _active_metrics = collected

    def on_instruction(_code: object, _offset: int) -> None:
        nonlocal count
        count += 1
        if most is not None and count > most:
            # What cleans up behind it is not to be stopped as well.
            monitoring.set_events(tool, 0)
            raise TooLong

    with free_tool(monitoring) as tool:
        try:
            monitoring.register_callback(tool, monitoring.events.INSTRUCTION, on_instruction)
            monitoring.set_events(tool, monitoring.events.INSTRUCTION)
            action()
        finally:
            monitoring.set_events(tool, 0)
            monitoring.register_callback(tool, monitoring.events.INSTRUCTION, None)
            _active_metrics = previous
    return count, collected


@contextmanager
def free_tool(monitoring: Any) -> Iterator[int]:
    """The number of a tool of ``sys.monitoring`` that nobody uses, ours for as long as the block
    lasts."""
    for tool in range(6):
        if monitoring.get_tool(tool) is None:
            monitoring.use_tool_id(tool, "landaulet")
            try:
                yield tool
            finally:
                monitoring.free_tool_id(tool)
            return
    raise RuntimeError("no free sys.monitoring tool id available")
