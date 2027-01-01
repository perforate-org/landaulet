"""What is told of each element, of which the sum is taken."""

from __future__ import annotations

import ast

from .elements import Elements, call_of
from .polynomials import Polynomials
from .terms import Term


class Added:
    """Terms of which the sum is taken."""

    def __init__(self, elements: Elements) -> None:
        self._elements = elements
        self._polynomials = Polynomials(elements)

    def term(self, node: ast.expr) -> Term | None:
        """None if it is nothing known."""
        node = self._weighed(node)
        if self._polynomials.factors(node) is not None:
            each = "polynomial" if self._polynomials.of_element(node) else None
        else:
            each = self._power(node) or self._called(node)
        return Term(each) if each else None

    def _weighed(self, node: ast.expr) -> ast.expr:
        """Without what it is multiplied with that is of the element alone, or a number, where that
        is all that keeps it from being something known."""
        node = self._elements.meant(node)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Mult):
            for factor, other in ((node.left, node.right), (node.right, node.left)):
                if not self._elements.has_asked(factor) and self._is_called(other):
                    return self._weighed(other)
        return node

    def _is_called(self, node: ast.expr) -> bool:
        node = self._elements.meant(node)
        is_power = isinstance(node, ast.BinOp) and isinstance(node.op, (ast.Pow, ast.Mult))
        return isinstance(node, ast.Call) or is_power

    def _called(self, node: ast.expr) -> str | None:
        called, given = call_of(node)
        if called in ("abs", "fabs") and self._polynomials.is_difference(given[0]):
            return "distance"
        if called == "gcd" and len(given) == 2 and self._elements.are_both(given[0], given[1]):
            return "divisor"
        if called in ("sin", "cos"):
            asked = self._polynomials.of_element(given[0])
            return "wave" if [len(key) for key in asked] == [1] else None
        return "gaussian" if called == "exp" and self._is_less_square(given[0]) else None

    def _power(self, node: ast.expr) -> str | None:
        """What is asked for, as often as the element says."""
        called, given = call_of(node)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Pow):
            given = [node.left, node.right]
        elif called != "pow":
            return None
        base, power, *_ = given
        is_it = self._elements.is_asked(base) and self._elements.is_element(power)
        return "power" if is_it else None

    def _is_less_square(self, node: ast.expr) -> bool:
        """`-(element - asked) ** 2 / wide`"""
        node, is_less = self._elements.meant(node), False
        while not self._polynomials.is_square(node):
            if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
                inner, is_less = node.operand, not is_less
            elif self._is_scaled(node) and isinstance(node, ast.BinOp):
                inner = node.left
            else:
                return False
            node = self._elements.meant(inner)
        return is_less

    def _is_scaled(self, node: ast.expr) -> bool:
        is_scaled = isinstance(node, ast.BinOp) and isinstance(node.op, (ast.Div, ast.Mult))
        return is_scaled and not self._elements.has_element(node.right)
