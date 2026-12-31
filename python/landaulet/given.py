"""What a loop is given when it starts."""

from __future__ import annotations

import types
from typing import Any

from .loops import Loop
from .operands import Unknown
from .values import FIXED, Missing


def through(frame: types.FrameType, loop: Loop) -> tuple[Any, str]:
    """What a loop goes through, `Unknown` if that cannot be told, and how it is written."""
    if loop.through is None:
        return None, "while"
    try:
        value = loop.through.get(frame)
    except Unknown:
        return Unknown, loop.through.text
    if loop.through.text != ".0":
        return value, loop.through.text
    # One in brackets is given what it goes through by the function that it is written in.
    if type(value) in (type(iter([])), type(iter(()))):
        value = value.__reduce__()[1][0]
    outside = frame.f_back.f_locals if frame.f_back else {}
    names = (name for name, it in outside.items() if it is value)
    return value, next(names, "each")


def is_variable(frame: types.FrameType, name: str) -> bool:
    """Whether it is one that is set, and holds no function, class or module."""
    is_known = name in frame.f_locals or name in frame.f_globals
    return is_known and not isinstance(value_of(frame, name), FIXED)


def value_of(frame: types.FrameType, name: str) -> Any:
    """What a variable holds, in the function or outside."""
    return frame.f_locals.get(name, frame.f_globals.get(name, Missing))
