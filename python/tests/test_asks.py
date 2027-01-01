from __future__ import annotations

import ast
import linecache
import unittest

from landaulet.asks import asked
from landaulet.source import source_of

_PATH = "<asks of a test>"


def asks(written: str) -> str | None:
    """What the only loop in there asks."""
    linecache.cache[_PATH] = (len(written), None, written.splitlines(True), _PATH)
    source_of.cache_clear()
    for node in ast.walk(ast.parse(written)):
        iterated = getattr(node, "iter", None)
        if iterated is not None:
            place = (iterated.lineno, iterated.end_lineno)
            ask = asked(_PATH, (*place, iterated.col_offset, iterated.end_col_offset))
            return ask and f"{ask.gathers} {ask.each}"
    raise AssertionError("no loop")


class AsksTest(unittest.TestCase):
    def check(self, known: dict[str, str | None]) -> None:
        for written, ask in known.items():
            with self.subTest(written):
                self.assertEqual(asks(written), ask)

    def test_in_brackets(self) -> None:
        self.check(
            {
                "min(abs(e - x) for e in data)": "least distance",
                "max(x - abs(e - y) for e in data)": "least distance",
                "min(math.dist(e, x) for e in data)": "least points",
                "max(math.hypot(x - e, y - f) for e, f in data)": "most plane",
                "max(e ^ x for e in data)": "most xor",
                "min((e ^ x).bit_count() for e in data)": "least bits",
                'max(bin(x ^ e).count("1") for e in data)': "most bits",
                "min(-e * x + f for e, f in data)": "least line",
                "max(e * x + f * y for e, f in data)": "most direction",
                "max(e * x + f * y + g for e, f, g in data)": "most product",
                "sum(abs(e - x) for e in data)": "sum distance",
                "sum((e - x) ** 2 / w for e in data)": "sum polynomial",
                "sum(math.exp(-(((e - x) / 200) ** 2)) for e in data)": "sum gaussian",
                "sum(f * math.sin(e * x) for e, f in data)": "sum wave",
                "sum(math.gcd(x, e) for e in data)": "sum divisor",
                "sum(e * x**at for at, e in enumerate(data))": "sum power",
                "sum(e * pow(x, at, 97) for at, e in enumerate(data))": "sum power",
                "[name for name, its in data if x in its]": "any member",
                "sum(e * x for e in data if e > 0)": "sum polynomial",
            }
        )

    def test_in_a_loop(self) -> None:
        self.check(
            {
                "for e in data:\n  if abs(e - x) < abs(best - x):\n    best = e": "least distance",
                "for e in data:\n  best = max(best, e * x)": "most line",
                "for at in range(n):\n  best = min(best, abs(data[at] - data[x]))": "least distance",
                "for e in data:\n  a, b = e[0] - x, e[1] - y\n  d = a * a + b * b\n"
                "  if best is None or d < best:\n    best = d\n    found = e": "least plane",
                "for e in data:\n  total = (total * x + e) % 97": "sum power",
                "for e in data:\n  total += (e - x) ** 2": "sum polynomial",
            }
        )

    def test_what_is_not_known_is_not_told(self) -> None:
        self.check(
            {
                "sum(e for e in data)": None,
                "sum(x for e in data)": None,
                "sum(min(e, x) for e in data)": None,
                "sum(math.exp(e * x) for e in data)": None,
                "max(f(e, x) for e in data)": None,
                "min(abs(e * x - 1) + e for e in data)": None,
                "sum(e * x for e in data if e > x)": None,
                "for e in data:\n  table[e % x] += e * x": None,
                "for e in data:\n  state = (state ^ e) * 31 % 97 + x": None,
                "for e in data:\n  x = x * 2\n  total += e * x": None,
                "for e in data:\n  if e * x < limit:\n    found = e": None,
                "for e in data:\n  total += e * total": None,
                "for e in data:\n  total += abs(e - x)\n  if total > x:\n    break": None,
            }
        )


if __name__ == "__main__":
    unittest.main()
