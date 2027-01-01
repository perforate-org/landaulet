"""How ``format!`` and its like put values into a text.

The compiler writes the text around the values, and how each is to be shown, in bytes: see
``fmt::Arguments`` in the standard library.
"""

from __future__ import annotations

from collections.abc import Iterator
from dataclasses import dataclass
from typing import Any

from kinds import Type
from library.asked import Asked, known
from library.costs import Deed, cost, longest
from structure import behind
from values import Coll, Hidden, Made, Number, Ref, Unsupported

KINDS = ("tuple_field", "struct_field")
COUNTS = range(1, 6)

# What is made to be shown, and was not yet. Its second field is how long the text is at most.
READY, LENGTH = ("", 0), ("", 1)


@dataclass(frozen=True)
class Shown:
    """What it takes to show a value once, and how long its text is at most, if that is known."""

    steps: Number
    length: Number | None


@dataclass(frozen=True)
class Gap:
    """Where a value goes, and how many signs are put beside it or after its point at most."""

    beside: int
    is_named: bool


@known("Argument::new_display", "Argument::new_lower_exp", "Argument::new_lower_hex")
def _to_show(asked: Asked) -> Any:
    type_, sizes = asked.type(), asked.sizes()
    return _ready(asked, Shown(cost(asked.way, Deed.SHOW, type_, sizes), longest(type_, sizes)))


@known("Argument::new_debug")
def _to_debug(asked: Asked) -> Any:
    return _ready(asked, Shown(cost(asked.way, Deed.DEBUG, asked.type(), asked.sizes()), None))


def _ready(asked: Asked, shown: Shown) -> Made:
    asked.way.shown.append(shown)
    return Made("", {READY: True})


@known("Argument::from_usize")
def _width(asked: Asked) -> Any:
    """How many signs there are to be, of up to 4 bytes each, beside a value or after its point."""
    return _ready(asked, Shown(0, 4 * asked.held()))


@known("Arguments::from_str", "Arguments::new_const")
def _text(asked: Asked) -> Any:
    value = asked.held()
    length = {LENGTH: value.len} if isinstance(value, Coll) else {}
    return Made("", {READY: True} | length)


@known("Arguments::new")
def _arguments(asked: Asked) -> Any:
    """Takes what it takes to show each value as often as the text has it."""
    values, asked.way.shown = asked.way.shown, []
    if asked.types[1].behind.args[1:] != (Type(str(len(values))),):
        raise Unsupported("values to show that were made elsewhere")
    template = asked.held()
    plain, gaps = _parts(template.items if isinstance(template, Coll) else ())
    # One that is named may be shown more than once.
    times = len(gaps) if any(it.is_named for it in gaps) else 1
    steps: Number = 0
    length: Number | None = plain + sum(it.beside for it in gaps)
    for it in values:
        steps = steps + it.steps * times
        length = None if None in (length, it.length) else length + it.length * times
    asked.way.spend(steps)
    return Made("", {READY: True} | ({} if length is None else {LENGTH: length}))


def _parts(template: tuple[int, ...]) -> tuple[int, list[Gap]]:
    """How long the text around the values is, and where they go."""
    if not template:
        raise Unsupported("a text around values that is not known")
    plain, gaps, left = 0, [], iter(template)
    while first := next(left):
        if first < 0xC0:
            length = first if first < 0x80 else _number(left, 2)
            plain += len([next(left) for _ in range(length)])
        else:
            gaps.append(_gap(first, left))
    return plain, gaps


def _gap(first: int, left: Iterator[int]) -> Gap:
    """Reads what follows the first byte of a gap, whose bits say what does."""
    _flags = _number(left, 4) if first & 1 else 0
    width = _number(left, 2) if first & 2 else 0
    precision = _number(left, 2) if first & 4 else 0
    is_named = bool(first & 8)
    if is_named:
        _number(left, 2)
    # What fills it up to its width may be any sign, of up to 4 bytes.
    return Gap(4 * width + precision, is_named)


def _number(left: Iterator[int], count: int) -> int:
    return int.from_bytes(bytes(next(left) for _ in range(count)), "little")


@known(*(f"Formatter::debug_{it}{count}_finish" for it in KINDS for count in COUNTS))
def _debugged(asked: Asked) -> Any:
    """What ``derive(Debug)`` calls, with each field as a ``dyn Debug``."""
    for value, type_ in zip(asked.args, asked.types, strict=True):
        value = asked.memory.read(value) if isinstance(value, Ref) else value
        if isinstance(value, Hidden):
            sizes = asked.memory.sizes(value.type, value.value)
            asked.way.spend(cost(asked.way, Deed.DEBUG, value.type, sizes))
        elif "dyn" in str(type_):
            raise Unsupported("something to show of which the type is not known")
    return asked.any()


@known(
    "Formatter::write_fmt",
    "fmt::format",
    "format",
    "String::write_fmt",
    "Write::write_fmt",
    "io::_print",
)
def _written(asked: Asked) -> Any:
    shown = asked.args[-1]
    if not isinstance(shown, Made) or READY not in shown.own:
        raise Unsupported("something to show that was made elsewhere")
    length = shown.own.get(LENGTH)
    if asked.types[0].name == "&mut" and asked.type().name == "String":
        most = None if length is None else asked.coll().len + length
        asked.put(asked.memory.new(asked.type()) if most is None else Coll(asked.up_to(most)))
    if behind(asked.to).name == "String" and length is not None:
        return Coll(asked.up_to(length))
    return asked.any()


@known("Formatter::write_str", "Formatter::pad", "Write::write_str")
def _written_text(asked: Asked) -> Any:
    asked.way.spend(asked.coll(1).len)
    if asked.type().name == "String":
        asked.put(Coll(asked.coll().len + asked.coll(1).len))
    return asked.any()


@known("Formatter::precision", "Formatter::width", "Formatter::alternate", "Formatter::write_char")
def _how(asked: Asked) -> Any:
    return asked.any()


@known("Display::fmt", "LowerExp::fmt")
def _shown(asked: Asked) -> Any:
    asked.way.spend(cost(asked.way, Deed.SHOW, asked.type(), asked.sizes()))
    return asked.any()
