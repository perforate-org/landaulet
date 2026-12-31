"""Where the loops of a program are written."""

from __future__ import annotations

import ast
import linecache
from collections.abc import Iterator
from functools import cache
from typing import Optional, Union

Position = tuple[Optional[int], ...]
LoopNode = Union[ast.For, ast.While, ast.comprehension]


@cache
def source_of(path: str) -> Source | None:
    """None if it cannot be read."""
    try:
        return Source(ast.parse("".join(linecache.getlines(path))))
    except (SyntaxError, ValueError):
        return None


class Source:
    """What is written in a file."""

    def __init__(self, tree: ast.Module) -> None:
        self.around: dict[ast.AST, ast.AST] = {}
        self._loops: dict[Position, list[LoopNode]] = {}
        self._whiles: list[ast.While] = []
        for node in ast.walk(tree):
            self.around.update((inner, node) for inner in ast.iter_child_nodes(node))
            if isinstance(node, ast.While):
                self._whiles.append(node)
            elif isinstance(node, (ast.For, ast.comprehension)):
                # Python 3.12 says where the whole is, and later ones where what it goes through is.
                whole = node if isinstance(node, ast.For) else self.around[node]
                for place in (node.iter, whole):
                    self._loops.setdefault(_position(place), []).append(node)

    def loop(self, position: Position) -> LoopNode | None:
        """The loop that starts there."""
        found = self._loops.get(position, [])
        if found:
            return found[0] if len(found) == 1 else None
        line = position[0] or 0
        within = [it for it in self._whiles if it.lineno <= line <= (it.end_lineno or 0)]
        return max(within, key=lambda it: it.lineno, default=None)


def _position(node: ast.AST) -> Position:
    names = ("lineno", "end_lineno", "col_offset", "end_col_offset")
    return tuple(getattr(node, name, None) for name in names)


def parts_of(loop: LoopNode, around: dict[ast.AST, ast.AST]) -> Iterator[ast.AST]:
    """All that is done for each element."""
    if isinstance(loop, ast.While):
        yield from (loop.test, *loop.body)
    elif isinstance(loop, ast.For):
        yield from (loop.target, *loop.body)
    else:
        whole = around[loop]
        generators = getattr(whole, "generators", [])
        yield from (loop.target, *loop.ifs)
        yield from generators[generators.index(loop) + 1 :]
        made = (getattr(whole, name, None) for name in ("elt", "key", "value"))
        yield from (it for it in made if it is not None)


def places_of(loop: LoopNode) -> Iterator[str]:
    """The variables that hold the place of an element."""
    if isinstance(loop, ast.While) or not isinstance(loop.iter, ast.Call):
        return
    function, target = loop.iter.func, loop.target
    if not isinstance(function, ast.Name):
        return
    if function.id == "enumerate" and isinstance(target, ast.Tuple):
        target = target.elts[0]
    elif function.id != "range":
        return
    if isinstance(target, ast.Name):
        yield target.id
