"""A function as MIR has it."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, field

from kinds import UNIT, Type
from places import Part

START = "bb0"


@dataclass
class Function:
    name: str
    args: list[str]
    types: dict[str, Type]
    blocks: dict[str, list[str]]
    # What the source calls them, and what a closure holds.
    names: dict[str, str]
    # The types of fields that it reads.
    fields: list[tuple[Type, Part]] = field(default_factory=list)
    # Where loops begin, and what is still needed at the start of each block.
    heads: list[str] = field(default_factory=list)
    live: dict[str, set[str]] = field(default_factory=dict)
    # What its parameters stand for, in an instance of it.
    stands: dict[str, Type] = field(default_factory=dict)
    # What decides how long a run is.
    telling: set[str] = field(default_factory=set)

    @property
    def cuts(self) -> list[str]:
        """Where pieces of it start: the entry and the heads of its loops."""
        return [START, *self.heads]

    @property
    def returns(self) -> Type:
        return self.types["_0"]

    @property
    def given(self) -> list[Type]:
        return [self.types[it] for it in self.args]

    def needed(self, at: str) -> list[str]:
        """The locals that matter from there on. One of the type ``()`` never does."""
        live = (it for it in self.live[at] if self.types.get(it, UNIT) != UNIT)
        return self.args if at == START else sorted(live, key=lambda it: int(it[1:]))

    def called(self, size: str) -> str:
        """A size as the source has it: ``xs.len`` for ``_1.len``."""
        plain = size.lstrip("*")
        known = [it for it in self.names if f"{plain}.".startswith(f"{it}.")]
        if not known:
            return plain
        longest = max(known, key=len)
        return self.names[longest] + plain[len(longest) :]

    def statements(self) -> Iterable[str]:
        return (line for block in self.blocks.values() for line in block)
