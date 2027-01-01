"""What a loop asks of its data that is more than to compare, told from how it is written: the nearest
element, the value of a polynomial, and the like. Landaulet knows which of that has a better answer."""

from __future__ import annotations

import ast
from collections.abc import Iterator
from dataclasses import dataclass

from .elements import Elements
from .gathers import NEXT, OPPOSITE, Gathered, Gathering, is_most
from .source import Position, Source, parts_of, source_of
from .sums import Added
from .terms import Compared, Term


@dataclass(frozen=True)
class Ask:
    """What is told of each element and what is asked for, and how that is put together."""

    gathers: str
    each: str
    # The variables that hold what came of the elements before.
    kept: frozenset[str]

    def told(self) -> dict[str, str]:
        return {"gathers": self.gathers, "each": self.each}


def asked(path: str, position: Position) -> Ask | None:
    """What the loop that starts there asks. None if that is nothing known, or cannot be told."""
    source = source_of(path)
    node = source.loop(position) if source else None
    if source is None or node is None or isinstance(node, ast.While):
        return None
    return _Loop(source, node).ask()


class _Loop:
    def __init__(self, source: Source, loop: ast.For | ast.comprehension) -> None:
        self._around = source.around
        self._loop = loop
        parts = parts_of(loop, source.around)
        self._nodes = [node for part in parts for node in ast.walk(part)]
        stored = [
            it.id
            for it in self._nodes
            if isinstance(it, ast.Name) and isinstance(it.ctx, ast.Store)
        ]
        statements = loop.body if isinstance(loop, ast.For) else []
        # What is only a name for something else, and what is done.
        named = dict(_named(statements, stored))
        self._done = [it for it in statements if not any(name in named for name, _ in _set(it))]
        targets = {node.id for node in ast.walk(loop.target) if isinstance(node, ast.Name)}
        self._kept = frozenset(stored) - targets - set(named)
        self._elements = Elements(targets, named)
        self._gathering = Gathering(self._elements, self._kept)

    def ask(self) -> Ask | None:
        if any(map(self._is_member, self._nodes)):
            return Ask("any", "member", self._kept)
        gathered = self._gathered()
        if gathered is None:
            return None
        how, each = gathered.how, gathered.each
        if how == NEXT:
            return Ask("sum", "power", self._kept) if self._is_next(each) else None
        term = self._term(how, each)
        if term is None:
            return None
        return Ask(OPPOSITE[how] if term.is_less else how, term.each, self._kept)

    def _gathered(self) -> Gathered | None:
        if isinstance(self._loop, ast.comprehension):
            return self._gathering.in_brackets(self._loop, self._around)
        return self._gathering.by(self._done[0]) if len(self._done) == 1 else None

    def _term(self, how: str, each: ast.expr) -> Term | None:
        # What came of the elements before is no part of what is told of each.
        if self._kept.intersection(self._elements.names(each)):
            return None
        terms = Added(self._elements) if how == "sum" else Compared(self._elements)
        return terms.term(each)

    def _is_member(self, node: ast.AST) -> bool:
        """`wanted in element`"""
        if not isinstance(node, ast.Compare) or not isinstance(node.ops[0], (ast.In, ast.NotIn)):
            return False
        wanted, within = node.left, node.comparators[0]
        is_known = not self._kept.intersection(self._elements.names(wanted))
        return is_known and self._elements.is_asked(wanted) and self._elements.has_element(within)

    def _is_next(self, value: ast.expr) -> bool:
        """`state * by + element`, as the value of a polynomial is found."""
        if isinstance(value, ast.BinOp) and isinstance(value.op, ast.Mod):
            value = value.left
        if not isinstance(value, ast.BinOp) or not isinstance(value.op, (ast.Add, ast.Sub)):
            return False
        pairs = ((value.left, value.right), (value.right, value.left))
        return any(self._is_state(one) and self._elements.is_element(it) for one, it in pairs)

    def _is_state(self, node: ast.expr) -> bool:
        if not isinstance(node, ast.BinOp) or not isinstance(node.op, ast.Mult):
            return False
        is_before = self._gathering.is_before
        by = node.right if is_before(node.left) else node.left
        other = node.left if by is node.right else node.right
        is_state = isinstance(other, ast.Name) and is_before(other)
        return is_state and self._elements.is_asked(by) and not is_before(by)


def _named(statements: list[ast.stmt], stored: list[str]) -> Iterator[tuple[str, ast.expr]]:
    """The variables that are set once, before all else that is done, and to what."""
    for statement in statements:
        pairs = list(_set(statement))
        if not pairs or not all(_is_named(name, value, stored) for name, value in pairs):
            return
        yield from pairs


def _is_named(name: str, value: ast.expr, stored: list[str]) -> bool:
    is_own = any(isinstance(it, ast.Name) and it.id == name for it in ast.walk(value))
    return stored.count(name) == 1 and not is_own and not is_most(value)


def _set(statement: ast.stmt) -> Iterator[tuple[str, ast.expr]]:
    """The variables that a statement only gives a value: `a = b` or `a, b = c, d`."""
    if not isinstance(statement, ast.Assign) or len(statement.targets) != 1:
        return
    target, value = statement.targets[0], statement.value
    targets, values = [target], [value]
    if isinstance(target, ast.Tuple) and isinstance(value, ast.Tuple):
        targets, values = target.elts, value.elts
    names = [it.id for it in targets if isinstance(it, ast.Name)]
    if len(names) == len(targets) == len(values):
        yield from zip(names, values)
