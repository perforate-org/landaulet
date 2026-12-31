from __future__ import annotations

import unittest
from typing import Any

from landaulet.values import Values


class ChangesTest(unittest.TestCase):
    def fresh(self, before: Any, after: Any) -> int | None:
        """How much of the one after was not in the one before."""
        values = Values()
        values.number(before, "here")
        number = values.number(after, "here")
        assert number is not None
        return values.fresh.get(number)

    def test_what_is_new_is_told_by_the_least_way(self) -> None:
        all_ = list(range(64))
        self.assertEqual(self.fresh(all_[:-1], all_), 1)
        self.assertEqual(self.fresh(all_, all_[1:]), 0)
        self.assertEqual(self.fresh(all_[:-1], all_[1:]), 1)
        self.assertEqual(self.fresh(all_, [9, *all_[1:50], 9, *all_[51:]]), 2)
        self.assertEqual(self.fresh(all_, [number + 100 for number in all_]), 64)

    def test_what_has_no_order(self) -> None:
        self.assertEqual(self.fresh({1, 2, 3}, {1, 2, 3, 4}), 1)
        self.assertEqual(self.fresh({1: 2, 3: 4}, {1: 2, 3: 5}), 2)

    def test_within_others(self) -> None:
        rows = [(at, "row") for at in range(20)]
        self.assertEqual(self.fresh(rows, [*rows, (20, "row")]), 2)
        self.assertEqual(self.fresh("some text", "some longer text"), 7)

    def test_many_that_change_are_as_good_as_all(self) -> None:
        self.assertEqual(self.fresh([0] * 64, [at % 2 for at in range(64)]), 63)

    def test_nothing_is_told_of_the_first(self) -> None:
        values = Values()
        values.number([1, 2], "here")
        values.number([1, 2, 3], "there")
        self.assertEqual(values.fresh, {})


if __name__ == "__main__":
    unittest.main()
