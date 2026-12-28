import json
import unittest

from landaulet import Declared, Suite, at, by, cost, doubling


class SuiteTest(unittest.TestCase):
    def setUp(self) -> None:
        self.calls: list[tuple[list[int], int]] = []

        @cost("n", worst="n^2", name="total")
        def total(numbers: list[int], seen: list[int]) -> int:
            self.calls.append((list(numbers), len(seen)))
            return sum(numbers)

        self.suite = Suite()
        self.suite.add(
            total,
            doubling("n", 1, 5),
            lambda n: ([1] * n, []),
            fresh=lambda _, seen: seen.append(0),
            worst=(at("n", [3]), lambda n: ([9] * n, [])),
            rounds=8,
        )

    def test_describes_its_functions(self) -> None:
        described = json.loads(self.suite.answer(["describe"]))
        self.assertEqual(described["language"], "python")
        self.assertEqual(
            described["functions"],
            [
                {
                    "name": "total",
                    "average": "n",
                    "worst": "n^2",
                    "rounds": 8,
                    "points": [{"n": 1}, {"n": 2}, {"n": 4}],
                    "worst_points": [{"n": 3}],
                }
            ],
        )

    def test_a_work_round_readies_and_calls(self) -> None:
        self.suite.answer(["run", "total", "average", "work", "2", "n=2"])
        self.assertEqual(self.calls, [([1, 1], 1), ([1, 1], 2)])

    def test_a_fresh_round_does_not_call(self) -> None:
        self.suite.answer(["run", "total", "average", "fresh", "2", "n=2"])
        self.assertEqual(self.calls, [])

    def test_the_worst_has_its_own_input(self) -> None:
        self.suite.answer(["run", "total", "worst", "work", "1", "n=3"])
        self.assertEqual(self.calls, [([9, 9, 9], 1)])

    def test_refuses_what_it_does_not_know(self) -> None:
        for arguments in ([], ["run", "total"], ["run", "other", "worst", "work", "1"]):
            with self.assertRaises(SystemExit):
                self.suite.answer(arguments)
        with self.assertRaises(ValueError):
            self.suite.add(sum, at("n", [1]), lambda n: ([n],))

    def test_a_built_in_is_declared_beside_it(self) -> None:
        self.suite.add(sum, at("n", [1]), lambda n: ([n],), declared=Declared("sum", "n"))
        described = json.loads(self.suite.answer(["describe"]))
        self.assertEqual([each["name"] for each in described["functions"]], ["total", "sum"])

    def test_sizes_combine(self) -> None:
        self.assertEqual(
            by(at("m", [1, 2]), at("n", [3])), [{"m": 1, "n": 3}, {"m": 2, "n": 3}]
        )


if __name__ == "__main__":
    unittest.main()
