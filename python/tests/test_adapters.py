import json
import unittest

from landaulet import (
    Declared,
    Suite,
    at,
    cost,
    from_parametrize,
    from_pedantic,
    parametrize_points,
)


class AdaptersTest(unittest.TestCase):
    def test_parametrize_points_single_and_multi(self) -> None:
        self.assertEqual(parametrize_points("n", [4, 8]), [{"n": 4.0}, {"n": 8.0}])
        self.assertEqual(
            parametrize_points("x, y", [(2, 3), (4, 5)]),
            [{"x": 2.0, "y": 3.0}, {"x": 4.0, "y": 5.0}],
        )
        self.assertEqual(
            parametrize_points(("a", "b"), [(1, 2)]),
            [{"a": 1.0, "b": 2.0}],
        )
        with self.assertRaises(ValueError):
            parametrize_points("", [1])
        with self.assertRaises(ValueError):
            parametrize_points("x,y", [(1,)])

    def test_from_parametrize_wraps_single_value_builder(self) -> None:
        seen: list[int] = []

        @cost("n", name="total")
        def total(numbers: list[int]) -> int:
            seen.append(len(numbers))
            return sum(numbers)

        suite = Suite()
        suite.add(from_parametrize(total, "n", [3, 6], lambda n: [1] * n, rounds=2))
        described = json.loads(suite.answer(["describe"]))
        self.assertEqual(described["functions"][0]["points"], [{"n": 3.0}, {"n": 6.0}])
        suite.answer(["run", "total", "average", "work", "2", "n=6"])
        self.assertEqual(seen, [6, 6])

    def test_from_pedantic_runs_setup_per_round_with_args_and_kwargs(self) -> None:
        seen: list[tuple[list[int], int]] = []

        @cost("n", name="scale")
        def scale(numbers: list[int], *, factor: int) -> int:
            seen.append((list(numbers), factor))
            numbers.append(99)
            return sum(numbers) * factor

        suite = Suite()
        suite.add(
            from_pedantic(
                scale,
                at("n", [2]),
                lambda n: (([1] * n,), {"factor": 3}),
                rounds=2,
            )
        )
        suite.answer(["run", "scale", "average", "fresh", "2", "n=2"])
        self.assertEqual(seen, [])
        suite.answer(["run", "scale", "average", "work", "2", "n=2"])
        # Each round receives a fresh list from setup, unaffected by previous mutation.
        self.assertEqual(seen, [([1, 1], 3), ([1, 1], 3)])

    def test_from_pedantic_accepts_explicit_declared(self) -> None:
        bench = from_pedantic(
            sum,
            at("n", [4]),
            lambda n: [1] * n,
            declared=Declared("sum", "n"),
        )
        self.assertEqual(bench.cost().name, "sum")


if __name__ == "__main__":
    unittest.main()
