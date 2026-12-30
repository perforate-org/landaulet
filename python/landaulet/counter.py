"""Deterministic Python bytecode counter, domain metric recording, ghost mode, and tracemalloc."""

from __future__ import annotations

import os
import sys
import tracemalloc
from collections.abc import Callable, Iterator
from contextlib import contextmanager

_active_metrics: dict[str, int] | None = None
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


def count_run(action: Callable[[], None]) -> tuple[int, dict[str, int]]:
    """Runs ``action`` and returns ``(bytecode_instructions, recorded_metrics)``."""
    global _active_metrics
    monitoring = getattr(sys, "monitoring", None)
    if monitoring is None:
        raise RuntimeError("sys.monitoring requires Python 3.12 or later")
    tool = _acquire_tool(monitoring)
    count = 0
    collected: dict[str, int] = {}
    previous = _active_metrics
    _active_metrics = collected

    def on_instruction(_code: object, _offset: int) -> None:
        nonlocal count
        count += 1

    try:
        monitoring.register_callback(tool, monitoring.events.INSTRUCTION, on_instruction)
        monitoring.set_events(tool, monitoring.events.INSTRUCTION)
        action()
    finally:
        monitoring.set_events(tool, 0)
        monitoring.register_callback(tool, monitoring.events.INSTRUCTION, None)
        monitoring.free_tool_id(tool)
        _active_metrics = previous
    return count, collected


def _acquire_tool(monitoring: object) -> int:
    for tool_id in range(6):
        if monitoring.get_tool(tool_id) is None:  # type: ignore[attr-defined]
            monitoring.use_tool_id(tool_id, "landaulet")  # type: ignore[attr-defined]
            return tool_id
    raise RuntimeError("no free sys.monitoring tool id available")
