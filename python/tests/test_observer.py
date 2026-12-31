from __future__ import annotations

import json
import sys
import unittest
from collections import deque
from dataclasses import dataclass
from typing import Any

from landaulet import Bench, Declared, Inputs, Suite, at
from landaulet.observer import observe

calls = 0


def fibonacci(n: int) -> int:
    return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)


def counting(n: int) -> int:
    global calls
    calls += 1
    return calls if n == 0 else counting(n - 1)


def pushing(depth: int, at: list[int], found: list[list[int]]) -> None:
    if depth == 0:
        if at == [1, 0]:
            found.append(list(at))
        return
    for choice in (0, 1):
        at.append(choice)
        pushing(depth - 1, at, found)
        at.pop()


@dataclass
class Board:
    cells: list[int]


@unittest.skipUnless(hasattr(sys, "monitoring"), "needs sys.monitoring")
class ObserverTest(unittest.TestCase):
    def rows(self, function: Any, *arguments: Any) -> tuple[list[str], list[list[Any]]]:
        """The inputs of the function and its calls."""
        seen = observe(lambda: None, lambda: function(*arguments))
        self.assertIsNotNone(seen["calls"])
        names = [it["name"].rpartition(".")[2] for it in seen["functions"]]
        number = names.index(function.__name__)
        rows = [row for row in seen["calls"] if row[0] == number]
        return seen["functions"][number]["inputs"], rows

    def test_equal_values_have_the_same_number(self) -> None:
        inputs, rows = self.rows(fibonacci, 5)
        self.assertEqual(inputs, ["n"])
        self.assertEqual(len(rows), 15)
        self.assertEqual(len({tuple(row[2]) for row in rows}), 6)
        self.assertEqual({row[4] for row in rows}, {False})
        self.assertGreater(rows[0][5], rows[1][5])

    def test_variables_outside_are_inputs(self) -> None:
        inputs, rows = self.rows(counting, 3)
        self.assertEqual(inputs, ["n", "calls"])
        self.assertEqual({row[4] for row in rows}, {True})

    def test_a_change_undone_is_none(self) -> None:
        _, rows = self.rows(pushing, 2, [], [])
        self.assertEqual([row[4] for row in rows], [True, False, False, False, True, True, False])
        self.assertEqual({row[3] for row in rows}, {0})

    def test_objects_are_told_apart_by_what_they_hold(self) -> None:
        def look(_value: Any) -> None:
            pass

        def look_at(values: list[Any]) -> None:
            for value in values:
                look(value)

        def numbers(*values: Any) -> list[int | None]:
            seen = observe(lambda: None, lambda: look_at(list(values)))
            looks = next(at for at, it in enumerate(seen["functions"]) if it["name"].endswith("look"))
            return [row[2][0] for row in seen["calls"] if row[0] == looks]

        same = [([1, 2], [1, 2]), (Board([1]), Board([1])), ({1: "a"}, {1: "a"}), (deque([1]), deque([1]))]
        for one, other in same:
            first, second = numbers(one, other)
            self.assertIsNotNone(first)
            self.assertEqual(first, second)
        for one, other in [(1, True), ([1], (1,)), (Board([1]), Board([2]))]:
            first, second = numbers(one, other)
            self.assertNotEqual(first, second)
        # What only C can read, and what is too much to look at.
        self.assertEqual(numbers(iter([1]), [[at] for at in range(20_000)]), [None, None])
        around: list[Any] = []
        around.append(around)
        self.assertIsNotNone(numbers(around)[0])

    def test_an_error_ends_the_calls_it_leaves(self) -> None:
        def fail(n: int) -> None:
            if n == 0:
                raise ValueError
            fail(n - 1)

        def caught() -> int:
            try:
                fail(2)
            except ValueError:
                return fibonacci(1)
            return 0

        seen = observe(lambda: None, caught)
        self.assertEqual([row[1] for row in seen["calls"]], [None, 0, 1, 2, 0])

    def test_too_many_calls_are_not_looked_at(self) -> None:
        self.assertIsNone(observe(lambda: None, lambda: fibonacci(30))["calls"])

    def test_the_driver_observes_a_single_call(self) -> None:
        suite = Suite()
        inputs = Inputs(at("n", [5]), lambda n: (n,))
        suite.add(Bench(fibonacci, inputs, declared=Declared("fibonacci", "1.618^n")))
        self.assertEqual(json.loads(suite.answer(["describe"]))["observer"], "sys.monitoring")
        seen = json.loads(suite.answer(["observe", "fibonacci", "average", "work", "9", "n=5"]))
        self.assertEqual(len(seen["calls"]), 15)


if __name__ == "__main__":
    unittest.main()
