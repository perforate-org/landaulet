"""Makes the values that stand on the right of a ``=``."""

from __future__ import annotations

import re
from typing import Any

from arithmetic import COMPARE, SIGNS, Arithmetic
from kinds import Type, split
from memory import Memory
from operands import Operands
from places import Between
from program import Program
from structure import behind
from values import Code, Coll, Hidden, Made, Ref, Unsupported


class Making:
    """What one statement makes."""

    def __init__(self, memory: Memory) -> None:
        self._memory = memory
        self.operands = Operands(memory)
        self.arithmetic = Arithmetic(memory)

    @property
    def _program(self) -> Program:
        return self._memory.program

    def value(self, text: str, type_: Type) -> Any:
        """What stands on the right of a `=`."""
        for pattern, do in MAKES:
            if found := pattern.fullmatch(text):
                return do(self, type_, *found.groups())
        path, inner = _applied(text)
        return self._filled(type_, self._variant_in(type_, path), split(inner))

    def _operand(self, type_: Type, text: str) -> Any:
        try:
            return self.operands.value(text)
        except Unsupported:
            # What a constant is made of may be read elsewhere, but its type is known here.
            if not text.startswith("const "):
                raise
            return self._memory.new(type_)

    def _computed(self, type_: Type, sign: str, args: str) -> Any:
        a, b = map(self.operands.value, split(args))
        return self.arithmetic.compute(sign, a, b, type_)

    def _single(self, type_: Type, sign: str, arg: str) -> Any:
        value = self.operands.value(arg)
        if sign == "PtrMetadata":
            value = self._memory.read(value) if hasattr(value, "root") else value
            return value.len if isinstance(value, Coll) else self._memory.new(type_)
        if sign == "Not":
            return self.arithmetic.turned(value, type_)
        return self._memory.new(type_)

    def _which(self, _: Type, text: str) -> Any:
        """The number of the variant."""
        ref = self.operands.locate(self.operands.place(text))
        value, of = self._memory.read(ref), behind(self._memory.type_at(ref))
        if not isinstance(value, Made):
            raise Unsupported(f"the variant of a `{of}`")
        return self._memory.variant(of, value)

    def _borrowed(self, _: Type, mutable: str | None, text: str) -> Any:
        place = self.operands.place(text)
        if mutable and not (place.steps and isinstance(place.steps[-1], Between)):
            return self.operands.locate(place)
        if mutable:
            raise Unsupported("a part of a slice to write to")
        return self.operands.value(text)

    def _pointed(self, _: Type, function: str, type_: str) -> Code:
        """A function by its name, as the pointer that it becomes."""
        return Code(self._memory.type(f"{type_} {{{function}}}"))

    def _cast(self, type_: Type, text: str, kind: str) -> Any:
        value, of = self.operands.typed(text)
        if "dyn " in str(behind(type_)) and not isinstance(value, Ref):
            return Hidden(value, behind(of))
        if kind.startswith(("PointerCoercion", "BoxDeref", "PtrToPtr", "Subtype")):
            return value
        if kind in ("IntToInt", "IntToFloat", "FloatToInt", "FloatToFloat"):
            return self.arithmetic.cast(value, type_)
        raise Unsupported(f"a cast of the kind `{kind}`")

    def _tuple(self, type_: Type, text: str) -> Any:
        return self._filled(type_, "", split(text)) if text else ()

    def _array(self, type_: Type, text: str) -> Coll:
        element = self._program.element(behind(type_))
        repeated = split(text, ";")
        values = [self.operands.value(it) for it in split(repeated[0])]
        sizes = [self._memory.measured(element, it) for it in values]
        if len(repeated) > 1:
            count = behind(type_).args[1].name
            if not count.isdigit():
                raise Unsupported(f"the length of `{type_}`")
            return Coll(int(count), sizes[0])
        plain = values if all(map(is_known, values)) else None
        return Coll(len(values), self._memory.most(sizes) if sizes else {}, plain)

    def _struct(self, type_: Type, path: str, text: str) -> Made:
        parts = [it.split(": ", 1)[1] for it in split(text)]
        return self._filled(type_, self._variant_in(type_, path), parts)

    def _variant_in(self, type_: Type, path: str) -> str:
        """The variant that a path names, or nothing for a struct."""
        last = split(path, "::")[-1]
        return last if last in self._program.variants(behind(type_)) else ""

    def _filled(self, type_: Type, variant: str, parts: list[str]) -> Made:
        own = {(variant, at): self.operands.value(it) for at, it in enumerate(parts)}
        return Made("", own, variant or None)


def _applied(text: str) -> tuple[str, str]:
    """A path, and what stands in the brackets after it, if there are any."""
    if not text.endswith(")"):
        if not re.fullmatch(r"[\w:<>{}@/.,&*'\[\]()\- ;=!]+", text):
            raise Unsupported(f"`{text}`")
        return text, ""
    depth = 0
    for at in range(len(text) - 1, 0, -1):
        depth += (text[at] in ")]}") - (text[at] in "([{")
        if not depth:
            return text[:at], text[at + 1 : -1]
    raise Unsupported(f"`{text}`")


def is_known(value: Any) -> bool:
    return isinstance(value, int)


_OPERAND = r"(?:no_retag )?(?:copy|move|const) "

MAKES = [
    (re.compile(pattern, re.DOTALL), do)
    for pattern, do in [
        (rf"({_OPERAND}.*) as [^()]*?.*? \((\w+)(?:\(.*\))?\)", Making._cast),
        (r"(.+) as ((?:for<.*> )?fn\(.*) \(PointerCoercion\(ReifyFnPointer.*\)", Making._pointed),
        (rf"({_OPERAND}.*)", Making._operand),
        (r"(PtrMetadata|Not|Neg)\((.*)\)", Making._single),
        (rf"({'|'.join([*COMPARE, *SIGNS])})\((.*, .*)\)", Making._computed),
        (r"discriminant\((.*)\)", Making._which),
        (
            r"&(mut |raw mut |two_phase mut )?(?:raw const \(fake\) |raw const )?(.*)",
            Making._borrowed,
        ),
        (r"\((.*?),?\)", Making._tuple),
        (r"\[(.*)\]", Making._array),
        (r"(.*?) \{ (.*?),? \}", Making._struct),
    ]
]
