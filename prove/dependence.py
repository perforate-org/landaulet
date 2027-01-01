"""Which sizes decide on where a function goes, and what it takes."""

from __future__ import annotations

from typing import Any

import z3

from cuts import Cut


def variables(*terms: Any) -> set[str]:
    """The names of the unknowns in these."""
    found: set[str] = set()
    seen: set[int] = set()
    left = [it for it in terms if z3.is_expr(it)]
    while left:
        it = left.pop()
        if it.get_id() in seen:
            continue
        seen.add(it.get_id())
        if z3.is_const(it) and it.decl().kind() == z3.Z3_OP_UNINTERPRETED:
            found.add(it.decl().name())
        left += it.children()
    return found


def used(cuts: dict[str, Cut]) -> dict[str, set[str]]:
    """The sizes at each cut that decide on which way a piece goes, or what it takes."""
    found: dict[str, set[str]] = {at: set() for at in cuts}
    own = {at: {it: variables(size) for it, size in cut.here.items()} for at, cut in cuts.items()}
    for at, cut in cuts.items():
        spent: set[str] = set()
        for piece in cut.pieces:
            deciding = piece.where[len(cut.where) :]
            calls = [size for _, given in piece.way.calls for size in given.values()]
            spent |= variables(piece.way.steps, *deciding, *calls)
        found[at] = {it for it, names in own[at].items() if names & spent}
    changed = True
    while changed:
        changed = False
        for at, cut in cuts.items():
            for piece in [it for it in cut.pieces if it.way.to]:
                after = piece.way.after()
                names = variables(*(after[it] for it in found[piece.way.to] if it in after))
                more = {it for it, of in own[at].items() if of & names} - found[at]
                found[at] |= more
                changed |= bool(more)
    return found
