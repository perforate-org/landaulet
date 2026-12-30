"""Deterministic Python bytecode instruction counter via PEP 669 (`sys.monitoring`)."""

from __future__ import annotations

import sys
from collections.abc import Callable


def counter_name() -> str | None:
    """Name of the built-in self-counting backend on this Python version, if available."""
    return "sys.monitoring" if hasattr(sys, "monitoring") else None


def count_instructions(action: Callable[[], None]) -> int:
    """Runs ``action`` and returns the exact number of Python bytecode instructions executed."""
    monitoring = getattr(sys, "monitoring", None)
    if monitoring is None:
        raise RuntimeError("sys.monitoring requires Python 3.12 or later")
    tool = _acquire_tool(monitoring)
    count = 0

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
    return count


def _acquire_tool(monitoring: object) -> int:
    for tool_id in range(6):
        if monitoring.get_tool(tool_id) is None:  # type: ignore[attr-defined]
            monitoring.use_tool_id(tool_id, "landaulet")  # type: ignore[attr-defined]
            return tool_id
    raise RuntimeError("no free sys.monitoring tool id available")
