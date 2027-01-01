"""Numbers as they are. What is not known is made up, which shows as well what a bound has to allow."""

from __future__ import annotations

import random
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from structure import BITS
from values import Most, Number

if TYPE_CHECKING:
    from frames import Frame
    from mir import Function
    from walk import Way

# What is made up is seldom larger than this.
USUAL = (2, 4, 13)


class Actual:
    """Runs on numbers. ``run`` runs another function."""

    def __init__(self, chance: random.Random, run: Callable[[Way, Function, Frame], Any]) -> None:
        self._chance, self._run, self._made = chance, run, 0
        self._known: dict[str, Any] = {}
        self._most: dict[str, int] = {}
        # Whether something was made up.
        self.is_guess = False

    def fresh(self) -> str:
        self._made += 1
        return f"?{self._made}"

    def number(self, name: str, least: int, most: int) -> int:
        if name not in self._known:
            self.is_guess = True
            top = min(most, self._most.get(name, self._chance.choice(USUAL)))
            self._known[name] = self._chance.randint(max(least, 0), max(least, top, 0))
        return self._known[name]

    def truth(self, name: str) -> bool:
        if name not in self._known:
            self.is_guess = True
            self._known[name] = self._chance.random() < 0.5
        return self._known[name]

    def bound(self, name: str, most: int) -> None:
        self._most[name] = min(most, self._most.get(name, most))

    def choose(self, condition: Any) -> bool:
        return bool(condition)

    def larger(self, a: int, b: int) -> int:
        return max(a, b)

    def smaller(self, a: int, b: int) -> int:
        return min(a, b)

    def counted(self, value: Any) -> Most:
        return {"": int(value)} if isinstance(value, int) else {}

    def digits(self, of: int) -> int:
        return max(of, 0).bit_length()

    def product(self, a: int, b: int, type_: str) -> int:
        return a * b % 2 ** BITS[type_]

    def parted(self, a: int, b: int, type_: str) -> tuple[Number, Number]:
        return divmod(a, b) if b else (0, 0)

    def call(self, way: Way, function: Function, frame: Frame) -> Any:
        return self._run(way, function, frame)
