from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

from helping import HERE, SOURCE, TEXT, mir, over, rust

FUNCTIONS, _ = mir.read(TEXT)

BOUNDS = {
    "sum": "xs.len + 2",
    "pairs": "1.5 * xs.len + 0.5 * xs.len^2 + 2",
    "binary_search": "log2(xs.len) + 3",
    "search_halves": "log2(xs.len) + 2",
    "gcd": "log2(a) + 2 * log2(b) + 5",
    # Two loops, one in the other, but the inner one never goes back.
    "window": "3 * xs.len + 2",
    "next_greater": "3 * xs.len + 2",
    "merge": "xs.len + ys.len + 4",
    "partition": "xs.len + 2",
}

# What is known of how these grow, as `landaulet measure` tells it.
MEASURED = {"fib": ["1.618^n"], "knapsack": ["best.len * weights.len"]}

# One change each, and where: the bound of what was there before does not hold any more.
CHANGES = [
    ("sum", "total = total.wrapping_add(*x);", "for y in xs { total = total.wrapping_add(*y); }"),
    (
        "window",
        "let mut total = 0u64;\n    for end",
        "let mut total = 0u64;\n    for _ in xs { total += 1; }\n    for end",
    ),
    ("binary_search", "lo = mid + 1;", "lo += 1;"),
    ("search_halves", "&xs[mid + 1..]", "&xs[1..]"),
    ("partition", "let mut i = 0;", "let mut i = 0;\n    for _ in 0..last { small += 0; }"),
]


def answers(asked: dict[str, object]) -> dict[str, dict[str, dict[str, str]]]:
    command = [sys.executable, str(HERE.parent / "rust.py")]
    ran = subprocess.run(
        command, input=json.dumps(asked), capture_output=True, text=True, check=True
    )
    return json.loads(ran.stdout)


class Proves(unittest.TestCase):
    def test_bounds(self) -> None:
        found = rust.prove_all(FUNCTIONS, [*BOUNDS, *MEASURED], MEASURED)
        bounds = {name: it["proved"]["bound"] for name, it in found.items() if "proved" in it}
        self.assertEqual({it: bounds.get(it) for it in BOUNDS}, BOUNDS)
        # Of the base measured, which is rounded down, there is no bound: of one a little above it is.
        self.assertIn("1.619^n", bounds["fib"])
        self.assertIn("weights.len * best.len", bounds["knapsack"])
        for name, bound in bounds.items():
            self.assertEqual(over(FUNCTIONS, name, bound), [], name)

    def test_no_false_bounds(self) -> None:
        """What is proved of a function that was changed holds for what it does now."""
        source = SOURCE.read_text()
        for name, before, after in CHANGES:
            at = source.index(before, source.index(f"fn {name}("))
            source = source[:at] + after + source[at + len(before) :]
        with tempfile.TemporaryDirectory() as out:
            changed = pathlib.Path(out, "changed.rs")
            changed.write_text(source)
            functions, _ = mir.read(rust.emitted(changed))
        found = rust.prove_all(functions, [name for name, _, _ in CHANGES], {})
        for name, answer in found.items():
            with self.subTest(name):
                self.assertTrue(over(functions, name, BOUNDS[name]), "the change does nothing")
                if proved := answer.get("proved"):
                    self.assertEqual(over(functions, name, proved["bound"]), [], proved)
        self.assertTrue(any("proved" in it for it in found.values()))

    def test_what_never_ends(self) -> None:
        for name in ("kmp_table", "strides"):
            found = answers({"source": str(SOURCE), "only": name})
            self.assertIn("endless", found[name])

    def test_what_is_not_understood(self) -> None:
        for name in ("even", "joined"):
            self.assertIn("unsupported", rust.prove_all(FUNCTIONS, [name], {})[name])
        found = answers({"source": str(SOURCE), "only": "Counter::add"})
        self.assertEqual(found, {})


if __name__ == "__main__":
    unittest.main()
