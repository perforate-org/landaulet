"""Deterministic Python bytecode counter, domain metric recording, and tracemalloc helpers."""

from __future__ import annotations

import sys
import tracemalloc
from collections.abc import Callable, Iterator
from contextlib import contextmanager

_active_metrics: dict[str, int] | None = None


def counter_name() -> str | None:
    """Name of the built-in self-counting backend on this Python version, if available."""
    return "sys.monitoring" if hasattr(sys, "monitoring") else None


def record(metric: str, value: int) -> None:
    """Accumulates a deterministic domain metric (e.g. ``message_bytes``, ``queries``, ``space``).

    Values are summed across rounds during ``driver count`` and ignored during normal runs.
    """
    if _active_metrics is not None:
        _active_metrics[metric] = _active_metrics.get(metric, 0) + int(value)


@contextmanager
def track_memory(metric: str = "space") -> Iterator[None]:
    """Measures peak Python heap bytes allocated within the block via ``tracemalloc`` and records
    them under ``metric`` (default ``"space"``)."""
    if _active_metrics is None:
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
