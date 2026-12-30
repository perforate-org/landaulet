"""Recursions that say nothing of what they do: landaulet finds out what they solve again and what
they search in vain.

    PYTHONPATH=python landaulet measure --backend driver -- python3 python/examples/unsaid.py
"""

from __future__ import annotations

from collections.abc import Iterable

from landaulet import Bench, Inputs, Suite, at, cost


@cost("1.618^n")
def fibonacci(n: int) -> int:
    return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)


def _best(prices: list[int], left: int, path: str, kept: dict[object, int], key: str) -> int:
    """The most that a rod of the length ``left`` sells for, cut up."""
    known = (left, path) if key == "wrong" else left
    if known in kept:
        return kept[known]
    best = 0
    for length in range(1, left + 1):
        rest = _best(prices, left - length, f"{path}{length},", kept, key)
        best = max(best, prices[length - 1] + rest)
    kept[known] = best
    return best


@cost("n^2")
def cut(prices: list[int]) -> int:
    return _best(prices, len(prices), "", {}, "right")


@cost("2^n")
def cut_with_a_wrong_key(prices: list[int]) -> int:
    """The path is part of the key, though the best does not depend on it."""
    return _best(prices, len(prices), "", {}, "wrong")


@cost("n * 2^n")
def reach(steps: list[int], left: int, at: int = 0) -> bool:
    """Whether some of the steps add up to ``left``, found by trying all."""
    if at == len(steps):
        return left == 0
    return reach(steps, left - steps[at], at + 1) or reach(steps, left, at + 1)


def _prices(n: int) -> tuple[list[int]]:
    return ([length * 7 % 11 + length for length in range(1, n + 1)],)


def _suite() -> Suite:
    def on(sizes: Iterable[int], build: object) -> Inputs:
        return Inputs(at("n", sizes), build)  # type: ignore[arg-type]

    suite = Suite()
    suite.add(Bench(fibonacci, on(range(6, 19, 2), lambda n: (n,)), rounds=1))
    suite.add(Bench(cut, on(range(4, 25, 2), _prices), rounds=1))
    suite.add(Bench(cut_with_a_wrong_key, on(range(4, 12), _prices), rounds=1))
    # Only the last step fits.
    suite.add(Bench(reach, on(range(4, 13), lambda n: ([2] * (n - 1) + [1], 1)), rounds=1))
    return suite


if __name__ == "__main__":
    _suite().main()
