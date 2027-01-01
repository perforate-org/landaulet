"""How a loop puts together what it is told of each element."""

from __future__ import annotations

import ast
from collections.abc import Iterator, Mapping
from dataclasses import dataclass

from .elements import Elements, name_of

_LESS, _MORE = (ast.Lt, ast.LtE), (ast.Gt, ast.GtE)
_CALLS = {"min": "least", "max": "most", "sum": "sum"}
_MOST = ("min", "max")
OPPOSITE = {"least": "most", "most": "least"}
# Made of what came of the elements before.
NEXT = "next"


@dataclass(frozen=True)
class Gathered:
    """How something is put together, and what of."""

    how: str
    each: ast.expr


def is_most(value: ast.expr) -> bool:
    return isinstance(value, ast.Call) and name_of(value.func) in _MOST


class Gathering:
    """Of a loop, given its elements and the variables that hold what came of those before."""

    def __init__(self, elements: Elements, kept: frozenset[str]) -> None:
        self._elements = elements
        self._kept = kept

    def in_brackets(
        self, loop: ast.comprehension, around: Mapping[ast.AST, ast.AST]
    ) -> Gathered | None:
        """`min(... for element in data)`"""
        whole = around[loop]
        call = around[whole]
        if not isinstance(whole, (ast.GeneratorExp, ast.ListComp)) or len(whole.generators) > 1:
            return None
        if not isinstance(call, ast.Call) or call.args != [whole]:
            return None
        how = _CALLS.get(name_of(call.func))
        is_free = not any(map(self._elements.has_asked, loop.ifs))
        return Gathered(how, whole.elt) if how and is_free else None

    def by(self, done: ast.stmt) -> Gathered | None:
        """What a statement does, if it is all that is done for each element."""
        if isinstance(done, ast.If) and not done.orelse:
            return self._by_condition(done)
        if isinstance(done, ast.AugAssign):
            is_sum = isinstance(done.op, (ast.Add, ast.Sub)) and isinstance(done.target, ast.Name)
            return Gathered("sum", done.value) if is_sum else None
        if isinstance(done, ast.Assign) and isinstance(done.targets[0], ast.Name):
            return self._by_setting(done.targets[0].id, done.value)
        return None

    def _by_setting(self, name: str, value: ast.expr) -> Gathered | None:
        """`most = max(most, ...)` or `state = state * by + ...`"""
        if not isinstance(value, ast.Call):
            return Gathered(NEXT, value) if name in self._elements.names(value) else None
        others = [it for it in value.args if name_of(it) != name]
        is_it = is_most(value) and len(value.args) == 2 and len(others) == 1
        return Gathered(_CALLS[name_of(value.func)], others[0]) if is_it else None

    def _by_condition(self, done: ast.If) -> Gathered | None:
        for test in _either(done.test):
            found = self._than_before(test)
            if found and all(isinstance(it, ast.Assign) for it in done.body):
                return found
        # Only some of the elements, whatever is asked for.
        is_free = not self._elements.has_asked(done.test)
        return self.by(done.body[0]) if is_free and len(done.body) == 1 else None

    def _than_before(self, test: ast.expr) -> Gathered | None:
        """`... < least`, where that is what was kept of the elements before."""
        if not isinstance(test, ast.Compare) or len(test.ops) != 1:
            return None
        one, other, operator = test.left, test.comparators[0], test.ops[0]
        if not isinstance(operator, _LESS + _MORE):
            return None
        how = "least" if isinstance(operator, _LESS) else "most"
        if self.is_before(one):
            one, other, how = other, one, OPPOSITE[how]
        is_it = self.is_before(other) and not self.is_before(one)
        return Gathered(how, one) if is_it else None

    def is_before(self, node: ast.expr) -> bool:
        """Whether it is what came of the elements before."""
        names = set(self._elements.names(node))
        return bool(names & self._kept) and not self._elements.has_element(node)


def _either(test: ast.expr) -> Iterator[ast.expr]:
    """`least is None or ... < least`"""
    if isinstance(test, ast.BoolOp) and isinstance(test.op, ast.Or):
        yield from test.values
    else:
        yield test
