"""Functions that are given the same data in many calls, or go through it many times themselves:
landaulet finds out which of them go through all of it each time.

    PYTHONPATH=python landaulet measure --backend driver -- python3 python/examples/scans.py
"""

from __future__ import annotations

from bisect import bisect_left
from collections.abc import Callable

from landaulet import Bench, Inputs, Suite, at, cost

SIZES = (32, 48, 64, 96, 128, 192, 256)


@cost("n^2")
def common(ours: list[int], theirs: list[int]) -> int:
    """How many are in both."""
    return sum(1 for one in ours if one in theirs)


@cost("n")
def common_kept(ours: list[int], theirs: list[int]) -> int:
    known = set(theirs)
    return sum(1 for one in ours if one in known)


@cost("n^2")
def pairs(numbers: list[int], total: int) -> int:
    """How many have another with which they add up to the total."""
    found = 0
    for number in numbers:
        if total - number in numbers:
            found += 1
    return found


def _between(numbers: list[int], start: int, end: int) -> int:
    total = 0
    for place, number in enumerate(numbers):
        if start <= place < end:
            total += number
    return total


@cost("n^2")
def range_sums(numbers: list[int]) -> int:
    middle = len(numbers) // 2
    return max(_between(numbers, start, start + middle) for start in range(len(numbers)))


def _place(numbers: list[int], wanted: int) -> int:
    return bisect_left(numbers, wanted)


@cost("n")
def places(numbers: list[int]) -> int:
    ordered = sorted(numbers)
    return sum(_place(ordered, number) for number in numbers)


@cost("n^2")
def shares(numbers: list[int]) -> float:
    """The greatest is looked for anew for each."""
    total = 0.0
    for number in numbers:
        total += number / max(numbers)
    return total


@cost("n^2")
def without_doubles(numbers: list[int]) -> list[int]:
    """What is gone through is the same list but for one that is added now and then."""
    kept: list[int] = []
    for number in numbers:
        if number not in kept:
            kept.append(number)
    return kept


def _dot(row: list[int], column: list[int]) -> int:
    total = 0
    for one, other in zip(row, column):
        total += one * other
    return total


@cost("n^2")
def multiply(row: list[int]) -> int:
    """A row by as many columns."""
    return sum(_dot(row, [number + by for number in row]) for by in range(len(row)))


def _numbers(n: int) -> list[int]:
    return [place * 7919 % 10_007 + 1 for place in range(n)]


def _suite() -> Suite:
    def two(n: int) -> tuple[list[int], list[int]]:
        return ([number + 1 for number in _numbers(n)], _numbers(n))

    def one(n: int) -> tuple[list[int]]:
        return (_numbers(n),)

    functions: list[tuple[Callable[..., object], Callable[[int], tuple[object, ...]]]] = [
        (common, two),
        (common_kept, two),
        (pairs, lambda n: (_numbers(n), 1)),
        (range_sums, one),
        (places, one),
        (shares, one),
        (without_doubles, one),
        (multiply, one),
    ]
    suite = Suite()
    for function, build in functions:
        suite.add(Bench(function, Inputs(at("n", SIZES), build), rounds=1))
    return suite


if __name__ == "__main__":
    _suite().main()
