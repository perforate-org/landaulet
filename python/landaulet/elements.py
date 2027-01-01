"""What in an expression is of an element, and what is asked for."""

from __future__ import annotations

import ast
from collections.abc import Collection, Iterator, Mapping


class Elements:
    """Of a loop, given their names and the variables that only stand for something else."""

    def __init__(self, elements: Collection[str], named: Mapping[str, ast.expr]) -> None:
        self._elements = elements
        self._named = named

    def names(self, node: ast.AST) -> Iterator[str]:
        """The variables that it is made of in the end."""
        others = set(self._no_part(node))
        for it in ast.walk(node):
            if not isinstance(it, ast.Name) or it in others:
                continue
            if it.id in self._named:
                yield from self.names(self._named[it.id])
            else:
                yield it.id

    def _no_part(self, node: ast.AST) -> Iterator[ast.AST]:
        for it in ast.walk(node):
            if isinstance(it, ast.Call):
                yield it.func
            elif isinstance(it, ast.Subscript) and self.has_element(it.slice):
                # Where there is another for each element, that is what counts, not what holds them.
                yield it.value

    def has_element(self, node: ast.AST) -> bool:
        """Whether it may be another for each element."""
        return any(name in self._elements for name in self.names(node))

    def has_asked(self, node: ast.AST) -> bool:
        """Whether anything in it may be what is asked for."""
        return any(name not in self._elements for name in self.names(node))

    def is_asked(self, node: ast.AST) -> bool:
        """Whether it is the same for all elements, and no mere number."""
        return self.has_asked(node) and not self.has_element(node)

    def is_element(self, node: ast.AST) -> bool:
        """Whether it is of the element alone."""
        return self.has_element(node) and not self.has_asked(node)

    def are_both(self, one: ast.expr, other: ast.expr) -> bool:
        """Whether one is of the element alone and the other what is asked for."""
        pairs = ((one, other), (other, one))
        return any(self.is_element(it) and self.is_asked(asked) for it, asked in pairs)

    def meant(self, node: ast.expr) -> ast.expr:
        """What a variable stands for."""
        while isinstance(node, ast.Name) and node.id in self._named:
            node = self._named[node.id]
        return node


def call_of(node: ast.expr) -> tuple[str, list[ast.expr]]:
    """The last name of what is called, and what it is given. Nothing if it is no such call, or one
    that is given something by name."""
    if not isinstance(node, ast.Call) or node.keywords or not node.args:
        return "", []
    function = node.func
    name = function.attr if isinstance(function, ast.Attribute) else getattr(function, "id", "")
    return name, node.args


def name_of(function: ast.expr) -> str:
    return function.id if isinstance(function, ast.Name) else ""
