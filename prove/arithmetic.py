"""Sums, comparisons and the like, as the machine has them."""

from __future__ import annotations

import operator
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

import z3

from kinds import Type
from memory import Memory
from structure import BITS, UNSIGNED
from values import Number
from world import World, span

COMPARE: dict[str, Callable[[Any, Any], Any]] = {
    "Lt": operator.lt,
    "Le": operator.le,
    "Gt": operator.gt,
    "Ge": operator.ge,
    "Eq": operator.eq,
    "Ne": operator.ne,
}


SIGNS = ["AddUnchecked", "SubUnchecked", "MulUnchecked", "ShlUnchecked", "ShrUnchecked"]


SIGNS += ["Add", "Sub", "Mul", "Div", "Rem", "BitAnd", "BitOr", "BitXor", "Shl", "Shr", "Cmp"]


def negated(value: Any) -> Any:
    return (not value) if isinstance(value, bool) else z3.Not(value)


def is_truth(value: Any) -> bool:
    return isinstance(value, bool) or z3.is_bool(value)


def is_number(value: Any) -> bool:
    return not is_truth(value) and (isinstance(value, int) or z3.is_expr(value))


@dataclass
class Arithmetic:
    """Sums and the like, as the machine has them."""

    memory: Memory

    @property
    def world(self) -> World:
        return self.memory.world

    def compute(self, sign: str, a: Any, b: Any, type_: Type) -> Any:
        if sign in COMPARE:
            plain = all(map(is_number, (a, b))) or all(map(is_truth, (a, b)))
            return COMPARE[sign](a, b) if plain else self.memory.new(Type("bool"))
        if type_.name not in BITS or not (is_number(a) and is_number(b)):
            return self.memory.new(type_)
        made = {"Add": self._sum, "Sub": self._difference, "Mul": self._product}
        made |= {"Div": self._quotient, "Rem": self._rest, "BitAnd": self._both}
        made |= {"Shr": self._shifted, "Shl": self._raised}
        do = made.get(sign.removesuffix("Unchecked"))
        return do(a, b, type_) if do else self.memory.new(type_)

    def wrapped(self, number: Number, type_: Type) -> Number:
        """A sum or a difference as the machine has it."""
        least, most = span(type_.name)
        top = 2 ** BITS[type_.name]
        if isinstance(number, int):
            return (number - least) % top + least
        if self.world.choose(z3.And(number >= least, number <= most)):
            return number
        return number + top if self.world.choose(number < least) else number - top

    def _sum(self, a: Number, b: Number, type_: Type) -> Number:
        return self.wrapped(a + b, type_)

    def _difference(self, a: Number, b: Number, type_: Type) -> Number:
        return self.wrapped(a - b, type_)

    def _product(self, a: Number, b: Number, type_: Type) -> Number:
        if type_.name not in UNSIGNED:
            return self.memory.new(type_)
        return self.world.product(a, b, type_.name)

    def _quotient(self, a: Number, b: Number, type_: Type) -> Number:
        return self._divided(a, b, type_, 0)

    def _rest(self, a: Number, b: Number, type_: Type) -> Number:
        return self._divided(a, b, type_, 1)

    def _divided(self, a: Number, b: Number, type_: Type, which: int) -> Number:
        if type_.name not in UNSIGNED:
            return self.memory.new(type_)
        return self.world.parted(a, b, type_.name)[which]

    def _shifted(self, a: Number, by: Number, type_: Type) -> Number:
        if isinstance(by, int) and type_.name in UNSIGNED:
            return self.world.parted(a, 2 ** (by % BITS[type_.name]), type_.name)[0]
        return self.memory.new(type_)

    def _raised(self, a: Number, by: Number, type_: Type) -> Number:
        if isinstance(by, int) and type_.name in UNSIGNED:
            return self.world.product(a, 2 ** (by % BITS[type_.name]), type_.name)
        return self.memory.new(type_)

    def _both(self, a: Number, b: Number, type_: Type) -> Number:
        if isinstance(a, int) and isinstance(b, int):
            return a & b
        if type_.name not in UNSIGNED:
            return self.memory.new(type_)
        label = self.world.fresh()
        for it in (a, b):
            self.world.bound(label, it)
        return self.memory.any(type_, label)

    def turned(self, value: Any, type_: Type) -> Any:
        return negated(value) if is_truth(value) else self.memory.new(type_)

    def cast(self, value: Any, type_: Type) -> Any:
        """A number as another type has it."""
        if type_.name not in BITS or not is_number(value):
            return self.memory.new(type_)
        least, most = span(type_.name)
        if isinstance(value, int):
            return self.wrapped(value, type_)
        fits = self.world.choose(z3.And(value >= least, value <= most))
        return value if fits else self.memory.new(type_)
