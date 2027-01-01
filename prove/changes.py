"""What the turns of loops make of the sizes at their heads."""

from __future__ import annotations

import itertools
from collections.abc import Iterator
from functools import cached_property

from cuts import Cut
from function import START
from loops import Jump, groups
from reading import Indirect
from terms import Formula

# A size at a cut.
Node = tuple[str, str]


class Changes:
    """Of each size at a head, what the pieces that lead there make of it."""

    def __init__(self, cuts: dict[str, Cut], jumps: list[Jump]) -> None:
        self._cuts, self._jumps = cuts, jumps

    def tied(self, node: Node) -> frozenset[Node]:
        """The sizes that depend on each other from turn to turn, with this one."""
        return self._tied.get(node, frozenset({node}))

    def leading(self, group: frozenset[Node]) -> Iterator[tuple[str, str, Formula]]:
        """What each piece makes of these sizes: where it leads, where it starts, and a formula."""
        for node in group:
            for at, either in self._steps[node]:
                if either is None:
                    raise Indirect
                yield from ((node[0], at, formula) for formula in either)

    @cached_property
    def _steps(self) -> dict[Node, list[tuple[str, list[Formula] | None]]]:
        """Of each size at a head, what leads to it makes of it: from where, and no more than what."""
        found: dict[Node, list[tuple[str, list[Formula] | None]]] = {}
        for move in self._jumps:
            for size in self._cuts[move.to].here:
                try:
                    either = move.reading.either(move.after[size]) if size in move.after else None
                except Indirect:
                    either = None
                found.setdefault((move.to, size), []).append((move.at, either))
        return found

    @cached_property
    def _tied(self) -> dict[Node, frozenset[Node]]:
        """The sizes that depend on each other from turn to turn."""

        def leads(node: Node) -> Iterator[Node]:
            for at, either in self._steps.get(node, []):
                if at != START:
                    for term in itertools.chain.from_iterable(either or ()):
                        yield from ((at, it) for it in (*term.sizes, *term.args))

        return groups(self._steps, leads)
