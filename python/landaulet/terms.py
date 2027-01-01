"""What is told of each element, given what is asked for."""

from __future__ import annotations

import ast
from collections.abc import Callable, Iterator
from dataclasses import dataclass

from .elements import Elements, call_of
from .polynomials import Polynomials

# What a distance is of, by how many numbers each of the two has.
_SIDES = {1: "distance", 2: "plane"}
# What a product is, by how many numbers that are asked for are in it.
_PRODUCTS = {0: None, 1: "line"}


@dataclass(frozen=True)
class Term:
    """What is told of each element, or the less the more that is."""

    each: str
    is_less: bool = False


class Compared:
    """Terms of which the least or the most is taken."""

    def __init__(self, elements: Elements) -> None:
        self._elements = elements
        self._polynomials = Polynomials(elements)

    def term(self, node: ast.expr) -> Term | None:
        """None if it is nothing known."""
        node, is_less = self._alone(node)
        kinds: tuple[Callable[[ast.expr], str | None], ...]
        kinds = (self._apart, self._of_bits, self._product)
        each = next(filter(None, (kind(node) for kind in kinds)), None)
        return Term(each, is_less) if each else None

    def _alone(self, node: ast.expr) -> tuple[ast.expr, bool]:
        """Without what is added to all alike, which changes nothing of which is the least, and
        whether the least of what is left is the most of it."""
        node = self._elements.meant(node)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            inner, is_less = self._alone(node.operand)
            return inner, not is_less
        if not isinstance(node, ast.BinOp) or not isinstance(node.op, (ast.Add, ast.Sub)):
            return node, False
        if not self._elements.has_element(node.right):
            return self._alone(node.left)
        if not self._elements.has_element(node.left):
            inner, is_less = self._alone(node.right)
            return inner, is_less != isinstance(node.op, ast.Sub)
        return node, False

    def _apart(self, node: ast.expr) -> str | None:
        """How far two are from each other, or the square of that."""
        called, given = call_of(node)
        if called in ("abs", "fabs"):
            return "distance" if self._polynomials.is_difference(given[0]) else None
        if called == "dist":
            return "points" if self._elements.are_both(given[0], given[-1]) else None
        if called == "sqrt":
            return self._apart(self._elements.meant(given[0]))
        sides = given if called == "hypot" else list(self._added(node))
        is_side = self._polynomials.is_difference if given else self._polynomials.is_square
        return _SIDES.get(len(sides), "points") if all(map(is_side, sides)) else None

    def _added(self, node: ast.expr) -> Iterator[ast.expr]:
        node = self._elements.meant(node)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            yield from self._added(node.left)
            yield from self._added(node.right)
        else:
            yield node

    def _of_bits(self, node: ast.expr) -> str | None:
        """`element ^ asked`, or `(element ^ asked).bit_count()` or `bin(...).count("1")`."""
        if self._is_xor(node):
            return "xor"
        function = node.func if isinstance(node, ast.Call) else None
        if not isinstance(function, ast.Attribute):
            return None
        inner = self._elements.meant(function.value)
        called, given = call_of(inner)
        if function.attr == "count" and called == "bin":
            inner = self._elements.meant(given[0])
        elif function.attr != "bit_count":
            return None
        return "bits" if self._is_xor(inner) else None

    def _is_xor(self, node: ast.expr) -> bool:
        if not isinstance(node, ast.BinOp) or not isinstance(node.op, ast.BitXor):
            return False
        return self._elements.are_both(node.left, node.right)

    def _product(self, node: ast.expr) -> str | None:
        """That of the element as a vector and what is asked for, or the same and a number."""
        count = len(self._polynomials.of_element(node))
        if count == 2 and not (self._polynomials.factors(node) or {}).get((), False):
            return "direction"
        return _PRODUCTS.get(count, "product")
