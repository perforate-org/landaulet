"""What a loop does with the variables that it reads, told from how it is written: that tells what its
data could be kept as instead."""

from __future__ import annotations

import ast
from collections.abc import Iterable
from enum import IntEnum

from .source import LoopNode, Position, Source, parts_of, places_of, source_of

_ORDERS = (ast.Lt, ast.LtE, ast.Gt, ast.GtE)
_EQUALS = (ast.Eq, ast.NotEq, ast.Is, ast.IsNot)
# What only puts together what it is given.
_WHOLES = (ast.Tuple, ast.List, ast.Set, ast.Dict)
_GATHERS = ("add", "append", "extend", "update")


class Use(IntEnum):
    """The later, the more it takes to answer without going through all."""

    # The same is done with each element, whatever it holds.
    FREE = 0
    # What an element holds is the same or not.
    EQUAL = 1
    # It comes before what an element holds, or after.
    ORDER = 2
    # It comes before or after the place of an element.
    PLACE = 3
    # Anything else may come of it.
    MIXED = 4


def uses(path: str, position: Position, names: Iterable[str]) -> list[Use] | None:
    """How the loop that starts there uses each of the names. None without its source."""
    source = source_of(path)
    node = source.loop(position) if source else None
    if source is None or node is None:
        return None
    reading = _Reading(source, node)
    return [reading.use(name) for name in names]


class _Reading:
    """What is done in a loop."""

    def __init__(self, source: Source, loop: LoopNode) -> None:
        self._around = source.around
        self._parts = list(parts_of(loop, source.around))
        self._nodes = [node for part in self._parts for node in ast.walk(part)]
        named = [node for node in self._nodes if isinstance(node, ast.Name)]
        # What may be another for each element.
        self._own = {node.id for node in named if isinstance(node.ctx, ast.Store)}
        self._places = set(places_of(loop))
        self._named = named

    def use(self, name: str) -> Use:
        nodes = (node for node in self._named if node.id == name)
        return max(map(self._use_at, nodes), default=Use.FREE)

    def _use_at(self, node: ast.Name) -> Use:
        if self._is_gathered(node):
            return Use.FREE
        if node.id in self._own:
            return Use.MIXED
        return self._use_of(node)

    def _is_gathered(self, node: ast.Name) -> bool:
        """Whether the loop only adds to it: `it += 1`, `it.append(1)` or `it = max(it, 1)`."""
        parent = self._around[node]
        if isinstance(parent, ast.AugAssign):
            return parent.target is node
        call = self._around[parent]
        if isinstance(parent, ast.Attribute) and isinstance(call, ast.Call):
            return parent.attr in _GATHERS and isinstance(self._around[call], ast.Expr)
        assigned = parent if isinstance(parent, ast.Assign) else call
        if not isinstance(assigned, ast.Assign) or not isinstance(assigned.value, ast.Call):
            return False
        function, targets = assigned.value.func, assigned.targets
        is_most = isinstance(function, ast.Name) and function.id in ("max", "min")
        is_own = isinstance(targets[0], ast.Name) and targets[0].id == node.id
        return is_most and is_own and parent in (assigned, assigned.value)

    def _use_of(self, node: ast.expr) -> Use:
        node, parent = self._whole(node)
        if isinstance(parent, ast.BinOp) and isinstance(parent.op, (ast.Add, ast.Sub)):
            # Compared all the same, if with a sum or what is left.
            node, parent = parent, self._around[parent]
            return self._compared(node, parent) if isinstance(parent, ast.Compare) else Use.MIXED
        if isinstance(parent, ast.Compare):
            return self._compared(node, parent)
        if isinstance(parent, ast.Call):
            return self._called(node, parent)
        is_free = isinstance(parent, (ast.stmt, ast.BoolOp, ast.IfExp, ast.comprehension))
        return Use.FREE if is_free or node in self._parts else Use.MIXED

    def _whole(self, node: ast.expr) -> tuple[ast.expr, ast.AST]:
        """The greatest expression around a variable that is the same for all elements, or only puts
        together what is, and what that is in."""
        parent = self._around[node]
        while isinstance(parent, ast.expr):
            if self._differs(parent) and not isinstance(parent, _WHOLES):
                break
            node, parent = parent, self._around[parent]
        return node, parent

    def _called(self, node: ast.expr, call: ast.Call) -> Use:
        method = call.func.attr if isinstance(call.func, ast.Attribute) else ""
        if method in _GATHERS and isinstance(self._around[call], ast.Expr):
            return Use.FREE
        return Use.ORDER if method == "startswith" and node in call.args else Use.MIXED

    def _differs(self, node: ast.AST) -> bool:
        """Whether an expression may be another for each element."""
        return any(isinstance(it, ast.Name) and it.id in self._own for it in ast.walk(node))

    def _compared(self, node: ast.expr, parent: ast.Compare) -> Use:
        sides = [parent.left, *parent.comparators]
        found = Use.FREE
        for operator, one, other in zip(parent.ops, sides, sides[1:]):
            if node in (one, other):
                found = max(
                    found, self._compared_with(operator, node, other if node is one else one)
                )
        return found

    def _compared_with(self, operator: ast.cmpop, node: ast.expr, other: ast.expr) -> Use:
        if not self._differs(other) and not self._differs(node):
            return Use.FREE
        if isinstance(operator, _EQUALS):
            return Use.EQUAL
        if not isinstance(operator, _ORDERS):
            return Use.MIXED
        is_place = isinstance(other, ast.Name) and other.id in self._places
        return Use.PLACE if is_place else Use.ORDER
