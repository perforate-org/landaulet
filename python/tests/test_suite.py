import json
import os
import sys
import unittest

from landaulet import Bench, Declared, Inputs, Row, Suite, at, by, cost, doubling


FEW = 4
N = 2


class Table:
    MOST = 8


class SuiteTest(unittest.TestCase):
    def setUp(self) -> None:
        self.calls: list[tuple[list[int], int]] = []

        @cost("if n <= FEW { n } else { 1 }, worst: n^2", name="total")
        def total(numbers: list[int], seen: list[int]) -> int:
            self.calls.append((list(numbers), len(seen)))
            return sum(numbers)

        self.suite = Suite()
        self.suite.add(
            Bench(
                total,
                Inputs(doubling("n", 1, 5), lambda n: ([1] * n, [])),
                fresh=lambda _, seen: seen.append(0),
                worst=Inputs(at("n", [3]), lambda n: ([9] * n, [])),
                rounds=8,
                in_a_row=Row("n", 9, lambda: ([], [])),
            )
        )

    def test_describes_its_functions(self) -> None:
        described = json.loads(self.suite.answer(["describe"]))
        self.assertEqual(described["language"], "python")
        self.assertIn(os.path.abspath(__file__), described["sources"])
        self.assertIn("def total(", described["functions"][0].pop("code"))
        self.assertEqual(
            described["functions"],
            [
                {
                    "name": "total",
                    "cost": "if n <= FEW { n } else { 1 }, worst: n^2",
                    "constants": {"FEW": 4},
                    "rounds": 8,
                    "points": [{"n": 1}, {"n": 2}, {"n": 4}],
                    "worst_points": [{"n": 3}],
                    "row": {"size": "n", "calls": 9},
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

    def test_calls_in_a_row_start_on_an_empty_input(self) -> None:
        self.suite.answer(["run", "total", "amortized", "work", "2"])
        self.assertEqual(self.calls, [([], 1), ([], 2)])

    def test_finds_the_constants(self) -> None:
        @cost("if n <= Table.MOST { n } else { f(x.len) * N }")
        def found() -> None: ...

        self.assertEqual(found.__cost__.constants, {"Table.MOST": 8, "N": 2})
        with self.assertRaises(NameError):
            cost("n * MISSING")(found)

    def test_refuses_what_it_does_not_know(self) -> None:
        for arguments in ([], ["run", "total"], ["run", "other", "worst", "work", "1"]):
            with self.assertRaises(SystemExit):
                self.suite.answer(arguments)
        one = Inputs(at("n", [1]), lambda n: ([n],))
        with self.assertRaises(ValueError):
            self.suite.add(Bench(sum, one))

    def test_a_built_in_is_declared_beside_it(self) -> None:
        one = Inputs(at("n", [1]), lambda n: ([n],))
        self.suite.add(Bench(sum, one, declared=Declared("sum", "n")))
        described = json.loads(self.suite.answer(["describe"]))
        self.assertEqual([each["name"] for each in described["functions"]], ["total", "sum"])
        self.assertIsNone(described["functions"][1]["code"])

    def test_a_reason_names_no_constant(self) -> None:
        @cost('n * list.index(n), keep(list.index): "never over FEW, or \\"16\\""')
        def count(numbers: list[int]) -> int:
            return len(numbers)

        self.assertEqual(count.__cost__.constants, {})

    def test_sizes_combine(self) -> None:
        self.assertEqual(
            by(at("m", [1, 2]), at("n", [3])), [{"m": 1, "n": 3}, {"m": 2, "n": 3}]
        )

    def test_batch_runs_multiple_entries(self) -> None:
        described = json.loads(self.suite.answer(["describe"]))
        if hasattr(os, "getsid"):
            self.assertEqual(described["batch_marker"], "getsid")
        lines = [
            json.dumps(["run", "total", "average", "work", "2", "n=2"]),
            "",
            json.dumps(["run", "total", "average", "fresh", "2", "n=2"]),
            json.dumps(["run", "total", "worst", "work", "1", "n=3"]),
        ]
        self.assertEqual(self.suite.answer(["batch"], batch_input=lines), "")
        self.assertEqual(self.calls, [([1, 1], 1), ([1, 1], 2), ([9, 9, 9], 1)])

    def test_count_reports_deterministic_bytecode_steps(self) -> None:
        described = json.loads(self.suite.answer(["describe"]))
        if not hasattr(sys, "monitoring"):
            self.assertNotIn("counter", described)
            return
        self.assertEqual(described["counter"], "sys.monitoring")
        first = json.loads(self.suite.answer(["count", "total", "average", "work", "2", "n=4"]))
        second = json.loads(self.suite.answer(["count", "total", "average", "work", "2", "n=4"]))
        fresh = json.loads(self.suite.answer(["count", "total", "average", "fresh", "2", "n=4"]))
        self.assertEqual(first, second)
        self.assertGreater(first["instructions"], fresh["instructions"])

    def test_record_and_track_memory_in_count(self) -> None:
        if not hasattr(sys, "monitoring"):
            return
        from landaulet import record, track_memory

        @cost("n, space: n, metric(message_bytes): n", name="pack")
        def pack(n: int) -> bytes:
            with track_memory("space"):
                data = bytes(n)
            record("message_bytes", len(data))
            return data

        suite = Suite()
        suite.add(Bench(pack, Inputs(at("n", [64]), lambda n: (n,)), rounds=2))
        counted = json.loads(suite.answer(["count", "pack", "average", "work", "2", "n=64"]))
        self.assertEqual(counted["metrics"]["message_bytes"], 128)
        self.assertGreaterEqual(counted["metrics"]["space"], 64)

    def test_states_are_counted_for_each_call_by_itself(self) -> None:
        if not hasattr(sys, "monitoring"):
            return
        from landaulet import state

        @cost("1.618^n, states: n", name="fibonacci")
        def fibonacci(n: int) -> int:
            state(n)
            return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)

        def ready(_n: int) -> None:
            state("readied")

        suite = Suite()
        inputs = Inputs(at("n", [5]), lambda n: (n,))
        suite.add(Bench(fibonacci, inputs, fresh=ready, rounds=2))

        def count(part: str) -> dict[str, int]:
            run = ["count", "fibonacci", "average", part, "2", "n=5"]
            return json.loads(suite.answer(run))["metrics"]

        self.assertEqual(count("work"), {"calls": 32, "states": 14, "solved": 32})
        self.assertEqual(count("fresh"), {"calls": 2, "states": 2, "solved": 2})

    def test_a_result_looked_up_is_not_solved_again(self) -> None:
        if not hasattr(sys, "monitoring"):
            return
        from landaulet import state

        def rods(length: int, kept: dict[int, int]) -> int:
            state(length)
            if length not in kept:
                kept[length] = 1 + sum(rods(rest, kept) for rest in range(length))
            return kept[length]

        suite = Suite()
        suite.add(Bench(cost("1", name="rods")(lambda n: rods(n, {})), Inputs(at("n", [6]), lambda n: (n,))))
        counted = json.loads(suite.answer(["count", "rods", "average", "work", "2", "n=6"]))
        # Length 0 asks for none, and is solved each of the 6 times; the 6 others once.
        self.assertEqual(counted["metrics"], {"calls": 44, "states": 14, "solved": 24})

    def test_nodes_on_the_way_to_a_result_are_live(self) -> None:
        if not hasattr(sys, "monitoring"):
            return
        from landaulet import node, useful

        @cost("2^n, nodes: 2^n", name="search")
        def search(depth: int, wanted: int, at: int = 0) -> None:
            with node():
                if depth > 0:
                    search(depth - 1, wanted, 2 * at)
                    search(depth - 1, wanted, 2 * at + 1)
                elif at == wanted:
                    useful()

        def nodes(wanted: int) -> dict[str, int]:
            suite = Suite()
            suite.add(Bench(search, Inputs(at("n", [3]), lambda n: (n, wanted)), rounds=2))
            run = ["count", "search", "average", "work", "2", "n=3"]
            return json.loads(suite.answer(run))["metrics"]

        self.assertEqual(nodes(5), {"nodes": 30, "live": 8})
        self.assertEqual(nodes(8), {"nodes": 30, "live": 0})

    def test_ghost_runs_only_during_count(self) -> None:
        if not hasattr(sys, "monitoring"):
            return
        from landaulet import ghost

        ghost_calls = 0

        @cost("n", name="ghost_demo")
        def ghost_demo(n: int) -> int:
            def on_ghost() -> None:
                nonlocal ghost_calls
                ghost_calls += 1

            ghost(on_ghost)
            return n

        suite = Suite()
        suite.add(Bench(ghost_demo, Inputs(at("n", [8]), lambda n: (n,)), rounds=2))
        suite.answer(["run", "ghost_demo", "average", "work", "2", "n=8"])
        self.assertEqual(ghost_calls, 0)
        suite.answer(["count", "ghost_demo", "average", "work", "3", "n=8"])
        self.assertEqual(ghost_calls, 3)


if __name__ == "__main__":
    unittest.main()
