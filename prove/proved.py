"""What is known of a function that is proved."""

from __future__ import annotations

import math
from collections.abc import Mapping
from dataclasses import dataclass, field
from fractions import Fraction
from typing import Any

from relations import Relation
from terms import Formula


@dataclass
class Proved:
    """What a function is known to take at most, and to return."""

    bound: Formula
    base: Fraction | None
    returns: list[Relation]
    # What a size of what it returns or writes is at most, where no relation says so.
    sizes: dict[str, Formula] = field(default_factory=dict)

    def most(self, name: str, given: Mapping[str, Any]) -> Any:
        """What such a size is at most, for what the function is given, if that can be told."""
        total: Any = 0
        for term, by in self.sizes.get(name, {}).items():
            if term.of or not set(term.sizes) <= set(given):
                return None
            total = total + math.prod((given[it] for it in term.sizes), start=math.ceil(by))
        return total if name in self.sizes else None
