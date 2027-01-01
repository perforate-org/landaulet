"""Reads what statements take: places and constants."""

from __future__ import annotations

import functools
import re
from dataclasses import replace
from typing import Any

from generics import put
from kinds import BOOL, UNIT, Type
from memory import Memory
from places import Between, Deref, Nth, Of, Part, Place, Unreadable, whole
from program import Program
from structure import BITS, behind
from values import At, Code, Coll, Made, Ref, Unsupported
from world import span

NUMBER = re.compile(rf"(-?\d+)_({'|'.join(BITS)})")
FLOAT = re.compile(r"-?[\d._]+(?:[eE][-+]?\d+)?_?(f32|f64)|.*<impl (f64|f32)>::\w+|(f32|f64)::\w+")
TEXT = re.compile(r'(b?)"((?:\\.|[^"\\])*)"', re.DOTALL)
LARGEST = re.compile(r"(?:.*<impl )?(\w+)>?::(MAX|MIN|BITS)")

STR = Type("&", (Type("str"),))


class Operands:
    """What is in the memory of a function, by how statements name it."""

    def __init__(self, memory: Memory) -> None:
        self.memory = memory

    @property
    def program(self) -> Program:
        return self.memory.program

    def typed(self, text: str) -> tuple[Any, Type]:
        """The value and the type of an operand."""
        text = text.removeprefix("no_retag ")
        if text.startswith("const "):
            return self._constant(text[6:])
        place = self.place(text.removeprefix("copy ").removeprefix("move "))
        if place.steps and isinstance(place.steps[-1], Between):
            return self._between(place)
        ref = self.locate(place)
        return self.memory.read(ref), self.memory.type_at(ref)

    def value(self, text: str) -> Any:
        return self.typed(text)[0]

    def place(self, text: str) -> Place:
        try:
            place = _reader(self.program)(text)
        except (Unreadable, IndexError) as error:
            raise Unsupported(f"`{text}`") from error
        stands = self.memory.stands
        if not stands:
            return place
        steps = (
            replace(it, type=put(it.type, stands)) if isinstance(it, Part) else it
            for it in place.steps
        )
        return replace(place, steps=tuple(steps))

    def locate(self, place: Place) -> Ref:
        """Where a place is, behind all the references on the way."""
        ref = Ref(place.local)
        for step in place.steps:
            if isinstance(step, Deref):
                held = self.memory.read(ref)
                ref = held if isinstance(held, Ref) else ref
            elif isinstance(step, Part):
                ref = ref.then(step)
            else:
                ref = ref.then(At(self._index(ref, step)))
        return ref

    def _index(self, ref: Ref, step: Of | Nth | Between) -> Any:
        if isinstance(step, Of):
            return self.memory.values[step.local]
        if isinstance(step, Nth):
            return step.at if step.at >= 0 else self.memory.read(ref).len + step.at
        raise Unsupported("a part of a part of a slice")

    def _between(self, place: Place) -> tuple[Coll, Type]:
        step = place.steps[-1]
        ref = self.locate(replace(place, steps=place.steps[:-1]))
        coll = self.memory.read(ref)
        len_ = coll.len - step.start + step.end
        whole_ = self.memory.type_at(ref)
        return replace(coll, len=len_, start=coll.start + step.start), _unsized(whole_)

    def _constant(self, text: str) -> tuple[Any, Type]:
        if text == "()":
            return (), UNIT
        if text in ("true", "false"):
            return text == "true", BOOL
        if text.startswith("'"):
            return Made(), Type("char")
        return _number(text) or _text(text) or self._named(text)

    def _named(self, text: str) -> tuple[Any, Type]:
        if text.startswith("ZeroSized: "):
            type_ = self.memory.type(text[11:])
            return Code(type_), type_
        known = self.program.constant(text)
        if isinstance(known, str):
            return self._constant(known)
        if known is not None:
            return self.memory.new(known), known
        if found := re.fullmatch(r"(.*)::(None|Continue|Break|Some|Ok|Err|[A-Z]\w*)", text):
            type_ = self.memory.type(found[1])
            if found[2] in self.program.variants(type_):
                return Made(variant=found[2]), type_
        if found := re.fullmatch(r"(.*)::(Some|Ok|Err|Break|Continue)\((.*)\)", text, re.DOTALL):
            return Made(variant=found[2]), self.memory.type(found[1])
        raise Unsupported(f"the constant `{text}`")


def _number(text: str) -> tuple[Any, Type] | None:
    if found := NUMBER.fullmatch(text):
        return int(found[1]), Type(found[2])
    if found := FLOAT.fullmatch(text):
        return Made(), Type(found[1] or found[2] or found[3])
    if found := LARGEST.fullmatch(text):
        return _largest(found[1], found[2])
    return None


def _text(text: str) -> tuple[Any, Type] | None:
    found = TEXT.fullmatch(text)
    if not found:
        return None
    signs = _bytes(found[2])
    return Coll(len(signs), items=list(signs) if found[1] else None), STR


ESCAPED = re.compile(r"\\(?:u\{([^}]*)\}|x(..)|(.))", re.DOTALL)
SIGNS = {"n": 10, "r": 13, "t": 9, "0": 0}


def _bytes(text: str) -> bytes:
    """A text as it is written in MIR."""

    def sign(found: re.Match[str]) -> bytes:
        if found[1]:
            return chr(int(found[1], 16)).encode()
        return bytes([int(found[2], 16) if found[2] else SIGNS.get(found[3], ord(found[3]))])

    made, at = b"", 0
    for found in ESCAPED.finditer(text):
        made += text[at : found.start()].encode() + sign(found)
        at = found.end()
    return made + text[at:].encode()


def _largest(name: str, which: str) -> tuple[Any, Type]:
    if name not in BITS:
        raise Unsupported(f"the constant `{name}::{which}`")
    if which == "BITS":
        return BITS[name], Type("u32")
    return span(name)[which == "MAX"], Type(name)


def _unsized(type_: Type) -> Type:
    return replace(behind(type_), args=behind(type_).args[:1])


@functools.cache
def _reader(program: Program) -> Any:
    return whole(program.type)
