"""Expressions that are polynomials of what is asked for."""

from __future__ import annotations

import ast

from .elements import Elements

# By what is asked for, as it is written, each time that it is a factor: whether what that is
# multiplied with may be another for each element.
Factors = dict[tuple[str, ...], bool]

# How many factors what is asked for may be there as.
_MOST = 4


class Polynomials:
    def __init__(self, elements: Elements) -> None:
        self._elements = elements

    def factors(self, node: ast.expr) -> Factors | None:
        """It multiplied out. None if it is no polynomial."""
        node = self._elements.meant(node)
        if not self._elements.has_element(node):
            return {(ast.dump(node),) if self._elements.has_asked(node) else (): False}
        if not self._elements.has_asked(node):
            return {(): True}
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.USub, ast.UAdd)):
            return self.factors(node.operand)
        return self._of_two(node) if isinstance(node, ast.BinOp) else None

    def of_element(self, node: ast.expr) -> list[tuple[str, ...]]:
        """What is asked for where the element says how much that counts."""
        return [key for key, of in (self.factors(node) or {}).items() if key and of]

    def is_difference(self, node: ast.expr) -> bool:
        """`element - asked`, each with whatever else is of it alone."""
        factors = self.factors(node) or {}
        is_alone = all(len(key) == 1 and not of for key, of in factors.items() if key)
        return is_alone and len(factors) > 1 and factors.get((), False)

    def is_square(self, node: ast.expr) -> bool:
        """Of a difference."""
        node = self._elements.meant(node)
        if not isinstance(node, ast.BinOp):
            return False
        is_same = isinstance(node.op, ast.Mult) and ast.dump(node.left) == ast.dump(node.right)
        is_two = isinstance(node.right, ast.Constant) and node.right.value == 2
        is_raised = isinstance(node.op, ast.Pow) and is_two
        return (is_same or is_raised) and self.is_difference(node.left)

    def _of_two(self, node: ast.BinOp) -> Factors | None:
        if isinstance(node.op, ast.Pow):
            return self._raised(node)
        left = self.factors(node.left)
        if isinstance(node.op, ast.Div):
            return left and self._divided(left, node.right)
        right = self.factors(node.right)
        if left is None or right is None:
            return None
        if isinstance(node.op, (ast.Add, ast.Sub)):
            return {key: left.get(key, False) or right.get(key, False) for key in {**left, **right}}
        return _times(left, right) if isinstance(node.op, ast.Mult) else None

    def _divided(self, factors: Factors, by: ast.expr) -> Factors | None:
        """A division is another factor, if by something of the element alone or what is asked for."""
        has_element = self._elements.has_element(by)
        if not self._elements.has_asked(by):
            return _times(factors, {(): has_element})
        return None if has_element else _times(factors, {("1 / " + ast.dump(by),): False})

    def _raised(self, node: ast.BinOp) -> Factors | None:
        power = node.right.value if isinstance(node.right, ast.Constant) else None
        product = base = self.factors(node.left)
        if base is None or not isinstance(power, int) or not 1 <= power <= _MOST:
            return None
        for _ in range(power - 1):
            product = product and _times(product, base)
        return product


def _times(one: Factors, other: Factors) -> Factors | None:
    product: Factors = {}
    for key, of_element in one.items():
        for more, also in other.items():
            both = tuple(sorted(key + more))
            product[both] = product.get(both, False) or of_element or also
    return product if all(len(key) <= _MOST for key in product) else None
