"""A function that calls others, and how its cost is made up of theirs::

    PYTHONPATH=python landaulet measure -- python3 python/examples/lookup.py
"""

import random
from bisect import bisect_left

from landaulet import Declared, Suite, at, by, cost, doubling


@cost("look(ys) * xs")
def count(xs: list[int], ys: list[int]) -> int:
    """How many of ``xs`` are in ``ys``, which is sorted."""
    found = 0
    for x in xs:
        if look(x, ys):
            found += 1
    return found


@cost("bisect_left(ys)")
def look(x: int, ys: list[int]) -> bool:
    place = bisect_left(ys, x)
    return place < len(ys) and ys[place] == x


def table(ys: int) -> list[int]:
    return list(range(0, 4 * ys, 4))


def one(ys: int) -> tuple[list[int], list[int], random.Random]:
    return [0], table(ys), random.Random(1)


def another(x: list[int], ys: list[int], numbers: random.Random) -> None:
    x[0] = numbers.randrange(4 * len(ys))


def many(xs: int, ys: int) -> tuple[list[int], list[int]]:
    numbers = random.Random(1)
    return [numbers.randrange(4 * ys) for _ in range(xs)], table(ys)


suite = Suite()
# CPython keeps the numbers up to 256 ready, so that a small table costs less.
lengths = doubling("ys", 2048, 65_536)
suite.add(
    lambda x, ys, _: bisect_left(ys, x[0]),
    lengths,
    one,
    declared=Declared("bisect_left", "log2(ys)"),
    fresh=another,
)
suite.add(lambda x, ys, _: look(x[0], ys), lengths, one, declared=look.__cost__, fresh=another)
suite.add(
    count,
    by(at("xs", [16, 64, 256]), at("ys", [2048, 8192, 32_768])),
    many,
    rounds=4,
)

if __name__ == "__main__":
    suite.main()
