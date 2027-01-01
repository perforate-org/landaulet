"""Where the pieces of a function start, and what is known there."""

from __future__ import annotations

import itertools
from collections.abc import Mapping
from dataclasses import dataclass
from typing import Any

from invariants import Kind, Relation
from unknowns import Piece

GIVEN = "given "


def given_as(sizes: Mapping[str, Any]) -> dict[str, Any]:
    """Sizes as those that a function was called with."""
    return {GIVEN + name: size for name, size in sizes.items()}


@dataclass
class Cut:
    """The entry or the head of a loop, and every piece that starts there."""

    at: str
    here: dict[str, Any]
    where: list[Any]
    given: dict[str, Any]
    pieces: list[Piece]
    # The sizes that a formula there speaks of, and what is known of them.
    names: list[str]
    known: list[Relation]

    def facts(self) -> list[Any]:
        return [it.holds(self.here) for it in self.known]

    def products(self) -> list[Any]:
        """Products of what is not below 0, which z3 does not think of by itself."""
        pairs = [it for it in self.known if it.kind in (Kind.LESS, Kind.AT_MOST)]
        gaps = [
            self.here[it.names[1]] - self.here[it.names[0]] - (it.kind is Kind.LESS) for it in pairs
        ]
        sizes = list(self.here.values())[:6]
        found = [a * b >= 0 for a, b in itertools.product(gaps[:12], sizes)]
        return found + [a * b >= 0 for a, b in itertools.combinations(gaps[:8], 2)]
