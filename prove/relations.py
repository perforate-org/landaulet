"""Simple relations between sizes."""

from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from enum import Enum
from typing import Any

Sizes = Mapping[str, Any]

# What a function was called with, by name.
GIVEN = "given "


def given_as(sizes: Mapping[str, Any]) -> dict[str, Any]:
    """Sizes as those that a function was called with."""
    return {GIVEN + name: size for name, size in sizes.items()}


class Kind(Enum):
    LESS = "<"
    AT_MOST = "<="
    AT_MOST_1_OVER = "<= 1 +"
    AT_MOST_2_OVER = "<= 2 +"
    SOME = ">= 1"
    TWO = ">= 2"
    TOGETHER = "+"


HOLDS: dict[Kind, Callable[..., Any]] = {
    Kind.LESS: lambda a, b: a < b,
    Kind.AT_MOST: lambda a, b: a <= b,
    Kind.AT_MOST_1_OVER: lambda a, b: a <= b + 1,
    Kind.AT_MOST_2_OVER: lambda a, b: a <= b + 2,
    Kind.SOME: lambda a: a >= 1,
    Kind.TWO: lambda a: a >= 2,
    Kind.TOGETHER: lambda a, b, c: a + b <= c,
}

# Each is said by any that stands before it.
CHAINS = (
    (Kind.LESS, Kind.AT_MOST, Kind.AT_MOST_1_OVER, Kind.AT_MOST_2_OVER),
    (Kind.TWO, Kind.SOME),
)


@dataclass(frozen=True)
class Relation:
    kind: Kind
    names: tuple[str, ...]

    def holds(self, sizes: Sizes) -> Any:
        return HOLDS[self.kind](*(sizes[it] for it in self.names))

    def is_about(self, names: Iterable[str]) -> bool:
        return set(self.names) <= set(names)
