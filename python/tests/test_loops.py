from __future__ import annotations

import sys
import unittest
from collections.abc import Iterator
from typing import Any

from landaulet.observer import observe


@unittest.skipUnless(hasattr(sys, "monitoring"), "needs sys.monitoring")
class LoopsTest(unittest.TestCase):
    def loops(self, function: Any, *arguments: Any) -> dict[str, tuple[dict[str, str], int]]:
        """What the loops do with what they read, and how often each ran, by what they go through."""
        seen = observe(lambda: None, lambda: function(*arguments))
        calls = [call[0] for call in seen["calls"]]
        found = {}
        for at, told in enumerate(seen["functions"]):
            if "uses" in told and told["uses"]:
                what = told["name"].rpartition(", ")[2]
                uses = zip(told["inputs"][1:-1], told["uses"][1:-1])
                found[what] = (dict(uses), calls.count(at))
        return found

    def test_what_is_compared(self) -> None:
        def look(rows: list[tuple[int, int]], wanted: int, most: int, end: int) -> int:
            count = 0
            for place, (key, value) in enumerate(rows):
                if key == wanted and value < most and place < end:
                    count += value
            return count

        used = {"wanted": "equal", "most": "order", "end": "place", "count": "free"}
        found = self.loops(look, [(1, 2), (3, 4)], 1, 9, 1)
        self.assertEqual(found, {"for rows": (used, 1)})

    def test_what_is_more_than_compared(self) -> None:
        def mix(numbers: list[int], by: int, state: int) -> int:
            for number in numbers:
                state = (state ^ number) * by
            return state

        found = self.loops(mix, [1, 2], 3, 4)
        self.assertEqual(found, {"for numbers": ({"by": "mixed", "state": "mixed"}, 1)})

    def test_what_is_known_of_it(self) -> None:
        def nearest(numbers: list[int], to: int, least: int) -> int:
            for number in numbers:
                least = min(least, abs(number - to))
            return least

        found = self.loops(nearest, [1, 2], 3, 4)
        self.assertEqual(found, {"for numbers": ({"to": "mixed", "least": "free"}, 1)})
        seen = observe(lambda: None, lambda: nearest([1, 2], 3, 4))
        asks = [told["asks"] for told in seen["functions"] if told.get("asks")]
        self.assertEqual(asks, [{"gathers": "least", "each": "distance"}])

    def test_one_in_another_and_one_in_brackets(self) -> None:
        def all_pairs(numbers: list[int]) -> int:
            count = 0
            for one in numbers:
                count += len([other for other in numbers[1:] if other - one == 1])
            return count

        found = self.loops(all_pairs, [1, 2, 3])
        self.assertEqual(found["for numbers"][1], 1)
        self.assertEqual(found["for numbers[1:]"], ({"one": "equal"}, 3))

    def test_one_that_stops_early_and_one_that_is_caught(self) -> None:
        def first(numbers: list[int], wanted: int) -> bool:
            for _ in range(3):
                try:
                    any(number == wanted for number in numbers)
                    raise ValueError
                except ValueError:
                    pass
            return True

        found = self.loops(first, [1, 2, 3], 1)
        self.assertEqual(found["for numbers"], ({"wanted": "equal"}, 3))
        self.assertEqual(found["for range(3)"][1], 1)

    def test_one_with_a_condition(self) -> None:
        def place(numbers: list[int], wanted: int) -> int:
            at = 0
            while numbers[at] != wanted:
                at += 1
            return at

        found = self.loops(place, [1, 2, 3], 3)
        self.assertEqual(found["while"][0]["wanted"], "equal")
        self.assertEqual(found["while"][1], 1)

    def test_what_a_loop_makes(self) -> None:
        def made(numbers: list[int], by: int) -> list[int]:
            return [number * by for number in numbers]

        def results(*each: int) -> Iterator[int]:
            seen = observe(lambda: None, lambda: [made([1, 2, 3], by) for by in each])
            for function, _, _, result, *_ in seen["calls"]:
                if seen["functions"][function]["name"].endswith("made, for numbers"):
                    yield result

        self.assertEqual(len(set(results(4, 5, 4))), 2)

    def test_what_cannot_be_told_is_said_to_be_so(self) -> None:
        class Odd:
            def __iter__(self) -> Iterator[int]:
                return iter([1, 2])

        def go(odd: list[Odd]) -> int:
            return sum(number for number in odd[0].__iter__())

        seen = observe(lambda: None, lambda: go([Odd()]))
        names = [told["name"].rpartition(", ")[2] for told in seen["functions"]]
        self.assertIn("for each", names)


if __name__ == "__main__":
    unittest.main()
