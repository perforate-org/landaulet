import json
import unittest
from array import array
from collections import deque

from landaulet import Bench, Declared, Inputs, Suite, at
from landaulet.sequences import read, replaced


class Graph:
    def __init__(self) -> None:
        self.edges = [(2, 1), (0, 3), (2, 1)]


def function(xs, text, graph, named):
    pass


class SequencesTest(unittest.TestCase):
    def test_reads_what_can_be_sorted(self) -> None:
        arguments = ([3, 1], "ab", Graph(), {"k": (1.5, 2), "one": [1], "mixed": [1, "a"]})
        self.assertEqual(
            read(function, arguments),
            {
                "xs": {"integers": [3, 1]},
                "text": {"text": "ab"},
                "graph.edges": {"ranks": [1, 0, 1]},
                "named['k']": {"numbers": [1.5, 2.0]},
            },
        )

    def test_puts_others_in_their_place(self) -> None:
        numbers, graph = [3, 1], Graph()
        given = {
            "xs": {"integers": [7, 7]},
            "text": {"text": "bb"},
            "graph.edges": {"ranks": [0, 1, 0]},
            "named['k']": {"numbers": [0.0, 0.5]},
        }
        new = replaced(function, (numbers, "ab", graph, {"k": (1.5, 2)}), given)
        self.assertEqual(new[1], "bb")
        self.assertEqual(new[3], {"k": (0.0, 0.5)})
        # What else refers to a list sees it too.
        self.assertEqual(numbers, [7, 7])
        self.assertEqual(graph.edges, [(0, 3), (2, 1), (0, 3)])

    def test_every_kind_of_sequence_stays_one(self) -> None:
        for value in ([2, 1], (2, 1), deque([2, 1]), array("q", [2, 1]), bytearray((2, 1)), b"\2\1"):
            with self.subTest(value=value):
                self.assertEqual(read(len, (value,)), {"obj": {"integers": [2, 1]}})
                (new,) = replaced(len, (value,), {"obj": {"integers": [5, 6]}})
                self.assertIs(type(new), type(value))
                self.assertEqual(list(new), [5, 6])

    def test_same_list_twice_is_one_sequence(self) -> None:
        both = [2, 1]
        self.assertEqual(list(read(function, (both, both))), ["xs"])


class GivenRunsTest(unittest.TestCase):
    def setUp(self) -> None:
        self.seen: list[list[int]] = []

        def climb(xs: list[int]) -> None:
            self.seen.append(list(xs))
            if xs[0] < 0:
                raise ValueError
            while xs[0] == 0:
                pass
            xs.sort()

        self.suite = Suite()
        inputs = Inputs(at("n", [2]), lambda n: ([2, 1],))
        self.suite.add(Bench(climb, inputs, declared=Declared("climb", "n")))
        self.run_of = ["climb", "average", "work", "2", "n=2"]

    def _with(self, values: list[int]) -> list[str]:
        return [*self.run_of, "with", json.dumps({"xs": {"integers": values}})]

    def test_tells_what_it_gives(self) -> None:
        self.assertEqual(
            json.loads(self.suite.answer(["given", *self.run_of])), {"xs": {"integers": [2, 1]}}
        )

    def test_each_round_starts_with_the_values_given(self) -> None:
        self.suite.answer(["run", *self._with([9, 8])])
        self.assertEqual(self.seen, [[9, 8], [9, 8]])

    @unittest.skipUnless(hasattr(__import__("sys"), "monitoring"), "needs Python 3.12")
    def test_what_fails_or_never_ends_counts_nothing(self) -> None:
        runs = [json.dumps(["run", *self._with(values)]) for values in ([3, 1], [-1, 0], [0, 1])]
        counts = self.suite.answer(["counts"], batch_input=runs).splitlines()
        self.assertGreater(json.loads(counts[0])["instructions"], 0)
        self.assertEqual(counts[1:], ["null", "null"])


if __name__ == "__main__":
    unittest.main()
