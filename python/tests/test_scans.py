from __future__ import annotations

import sys
import unittest
from typing import Any

from landaulet.observer import observe


class Held:
    __slots__ = ("items",)

    def __init__(self, items: list[int]) -> None:
        self.items = items


class Asked:
    """Whose attribute runs code."""

    count = 0

    @property
    def items(self) -> list[int]:
        self.count += 1
        return [1]


@unittest.skipUnless(hasattr(sys, "monitoring"), "needs sys.monitoring")
class ScansTest(unittest.TestCase):
    def scans(self, function: Any, *arguments: Any) -> list[tuple[str, list[str], int, int]]:
        """What is gone through: its name and inputs, how much it holds, and how much of it was."""
        seen = observe(lambda: None, lambda: function(*arguments))
        found = []
        for number, _, given, _, _, passed in seen["calls"]:
            told = seen["functions"][number]
            if "fixed" in told and ", for " not in told["name"]:
                name = told["name"].rpartition(", ")[2]
                found.append((name, told["inputs"], seen["held"].get(given[0], 1), passed))
        return found

    def test_how_far_a_search_goes(self) -> None:
        def search(items: list[int], wanted: int) -> None:
            _ = wanted in items
            _ = wanted + 1 not in items
            items.index(wanted)
            items.count(items[0])

        inputs = ["items", "wanted"]
        self.assertEqual(
            self.scans(search, [5, 6, 8, 9], 6),
            [
                ("in items", inputs, 4, 2),
                ("in items", ["items", "wanted + 1"], 4, 4),
                ("index items", inputs, 4, 2),
                ("count items", ["items", "items[0]"], 4, 4),
            ],
        )

    def test_what_goes_through_all(self) -> None:
        def least(held: Held) -> int:
            return min(held.items) + sum(held.items)

        inputs = ["held.items", "_"]
        self.assertEqual(
            self.scans(least, Held([3, 1])),
            [("min held.items", inputs, 2, 2), ("sum held.items", inputs, 2, 2)],
        )

    def test_a_scan_counts_as_part_of_the_call_around_it(self) -> None:
        def search(items: list[int]) -> bool:
            return -1 in items

        def steps(count: int) -> int:
            return observe(lambda: None, lambda: search(list(range(count))))["calls"][1][5]

        self.assertEqual(steps(100) - steps(10), 90)

    def test_no_code_of_the_program_is_run(self) -> None:
        def search(asked: Asked) -> bool:
            return 1 in asked.items

        asked = Asked()
        self.assertEqual(self.scans(search, asked), [])
        self.assertEqual(asked.count, 1)

    def test_what_is_no_list_is_not_gone_through(self) -> None:
        def search(items: Any) -> bool:
            return 1 in items

        for items in ({1, 2}, {1: 2}, range(3), [[1], 1]):
            self.assertEqual(self.scans(search, items), [])


if __name__ == "__main__":
    unittest.main()
