"""Functions that ask many times about the same data, for each of which it is known whether what each
question goes through could be gone through once instead. `crates/cli/tests/rescans.md` has what
landaulet says of them.

    PYTHONPATH=python landaulet measure --backend driver -- python3 python/examples/rescans.py
"""

from __future__ import annotations

import math
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

from landaulet import Bench, Inputs, Suite, at, cost

SIZES = (32, 40, 52, 68, 88, 112)


class Told:
    """The functions, with what is known of them."""

    def __init__(self) -> None:
        self.functions: list[Callable[..., Any]] = []

    def savable(self, _by: str) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
        """By what each question could be answered without going through all."""
        return self._told

    def needed(self, _why: str) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
        """Why each question needs all, or that nothing worth the trouble is known that would not."""
        return self._told

    def _told(self, function: Callable[..., Any]) -> Callable[..., Any]:
        # Whatever they take, it is what they go through again that is of interest.
        self.functions.append(cost("n^3")(function))
        return function


def main(told: Told) -> None:
    suite = Suite()
    for function in told.functions:
        inputs = Inputs(at("n", SIZES), lambda n: (_numbers(n),))
        suite.add(Bench(function, inputs, rounds=1))
    suite.main()


TOLD = Told()
savable, needed = TOLD.savable, TOLD.needed


# What a table by the value answers.


def _place_of(numbers: list[int], wanted: int) -> int:
    for place, number in enumerate(numbers):
        if number == wanted:
            return place
    return -1


@savable("hash")
def search(numbers: list[int]) -> int:
    return sum(_place_of(numbers, number ^ 1) for number in numbers)


def _price_of(items: list[tuple[int, int]], wanted: int) -> int | None:
    for name, price in items:
        if name == wanted:
            return price
    return None


@savable("hash")
def look_up(numbers: list[int]) -> int:
    items = [(number, number % 91) for number in numbers]
    return sum(_price_of(items, number) or 0 for number in reversed(numbers))


@dataclass
class _User:
    number: int
    name: str


def _user(users: list[_User], number: int) -> _User | None:
    return next((user for user in users if user.number == number), None)


@savable("hash")
def look_up_object(numbers: list[int]) -> int:
    users = [_User(number, f"user {number}") for number in numbers]
    found = [_user(users, number) for number in reversed(numbers)]
    return sum(len(user.name) for user in found if user)


def _spent(payments: list[tuple[int, int]], who: int) -> int:
    return sum(amount for payer, amount in payments if payer == who)


@savable("hash")
def group_sums(numbers: list[int]) -> int:
    payments = [(number % 17, number) for number in numbers]
    return max(_spent(payments, who) for who in range(len(numbers)))


class _Store:
    def __init__(self, numbers: list[int]) -> None:
        self.numbers = numbers

    def has(self, wanted: int) -> bool:
        for number in self.numbers:
            if number == wanted:
                return True
        return False


@savable("hash")
def search_in_object(numbers: list[int]) -> int:
    store = _Store(numbers)
    return sum(store.has(number + 1) for number in numbers)


@savable("hash")
def loops_in_one(numbers: list[int]) -> int:
    """No call goes through the data: the loop is in the function itself."""
    found = 0
    for one in numbers:
        for other in numbers:
            if one + 1 == other:
                found += 1
                break
    return found


@savable("hash")
def grows_between(numbers: list[int]) -> int:
    """What is searched gets one more now and then, which a table could get too."""
    seen: list[int] = []
    found = 0
    for number in numbers:
        found += _place_of(seen, number) >= 0
        seen.append(number)
    return found


@savable("hash")
def loops_in_any(numbers: list[int]) -> int:
    users = [_User(number, "") for number in numbers]
    return sum(any(user.number == number + 1 for user in users) for number in numbers)


@savable("hash")
def picks_in_one(numbers: list[int]) -> int:
    items = [(number % 17, number) for number in numbers]
    most = 0
    for who in range(len(numbers)):
        most = max(most, sum([amount for payer, amount in items if payer == who]))
    return most


@savable("hash")
def search_from_within(numbers: list[int]) -> int:
    def has(wanted: int) -> bool:
        for number in numbers:
            if number == wanted:
                return True
        return False

    return sum(has(number + 1) for number in numbers)


def _named(prices: dict[int, int], price: int) -> int | None:
    for name, its in prices.items():
        if its == price:
            return name
    return None


@savable("hash the other way around")
def search_by_value(numbers: list[int]) -> int:
    prices = {place: number for place, number in enumerate(numbers)}
    return sum(_named(prices, number + 1) or 0 for number in numbers)


# What sorting answers.


def _less(numbers: list[int], than: int) -> int:
    count = 0
    for number in numbers:
        if number < than:
            count += 1
    return count


@savable("sort")
def ranks(numbers: list[int]) -> int:
    return sum(_less(numbers, number) for number in numbers)


def _nearest(numbers: list[int], to: int) -> int:
    best = numbers[0]
    for number in numbers:
        if abs(number - to) < abs(best - to):
            best = number
    return best


@savable("sort")
def nearest(numbers: list[int]) -> int:
    return sum(_nearest(numbers, place * 37) for place in range(len(numbers)))


def _floor(numbers: list[int], of: int) -> int:
    best = -1
    for number in numbers:
        if best < number <= of:
            best = number
    return best


@savable("sort")
def greatest_below(numbers: list[int]) -> int:
    return sum(_floor(numbers, place * 37) for place in range(len(numbers)))


def _open_at(spans: list[tuple[int, int]], moment: int) -> int:
    count = 0
    for start, end in spans:
        if start <= moment < end:
            count += 1
    return count


@savable("sort")
def open_spans(numbers: list[int]) -> int:
    spans = [(number, number + number % 500) for number in numbers]
    return max(_open_at(spans, number) for number in numbers)


def _starting_with(words: list[str], start: str) -> int:
    count = 0
    for word in words:
        if word.startswith(start):
            count += 1
    return count


@savable("sort")
def prefixes(numbers: list[int]) -> int:
    words = [f"{number:05}" for number in numbers]
    return sum(_starting_with(words, word[:4]) for word in words)


def _far(numbers: list[int], from_: int) -> int:
    total = 0
    for number in numbers:
        total += abs(number - from_)
    return total


@savable("sort, prefix sums")
def distances(numbers: list[int]) -> int:
    return min(_far(numbers, number) for number in numbers)


def _smallest(numbers: list[int], place: int) -> int:
    return sorted(numbers)[place]


@savable("sort")
def in_order(numbers: list[int]) -> int:
    return sum(place * _smallest(numbers, place) for place in range(len(numbers)))


# What ranges of places are asked for.


def _between(numbers: list[int], start: int, end: int) -> int:
    total = 0
    for place, number in enumerate(numbers):
        if start <= place < end:
            total += number
    return total


@savable("prefix sums")
def range_sums(numbers: list[int]) -> int:
    middle = len(numbers) // 2
    return max(_between(numbers, start, start + middle) for start in range(len(numbers)))


def _least_between(numbers: list[int], start: int, end: int) -> int | None:
    least = None
    for place, number in enumerate(numbers):
        if start <= place < end and (least is None or number < least):
            least = number
    return least


@savable("sparse table")
def range_minima(numbers: list[int]) -> int:
    middle = len(numbers) // 2
    return sum(_least_between(numbers, by, by + middle) or 0 for by in range(len(numbers)))


# What a few numbers told once of the data answer, or another shape of it.


def _farthest(numbers: list[int], from_: int) -> int:
    most = 0
    for number in numbers:
        most = max(most, abs(number - from_))
    return most


@savable("least and greatest")
def farthest(numbers: list[int]) -> int:
    return min(_farthest(numbers, number) for number in numbers)


def _spread(numbers: list[int], around: int) -> int:
    total = 0
    for number in numbers:
        total += (number - around) ** 2
    return total


@savable("sums of powers")
def spreads(numbers: list[int]) -> int:
    return min(_spread(numbers, number) for number in numbers)


def _highest(lines: list[tuple[int, int]], at_: int) -> int:
    most = -(10**9)
    for slope, start in lines:
        most = max(most, slope * at_ + start)
    return most


@savable("convex hull")
def highest_line(numbers: list[int]) -> int:
    lines = [(number % 101 - 50, number) for number in numbers]
    return sum(_highest(lines, place * 3) for place in range(len(numbers)))


# What is gone through is not quite the same each time.


@savable("heap")
def least_first(numbers: list[int]) -> int:
    left = list(numbers)
    total = 0
    while left:
        least = min(left)
        left.remove(least)
        total = total * 3 % 1_000_003 + least
    return total


def _middle(numbers: list[int]) -> int:
    return sorted(numbers)[len(numbers) // 2]


@savable("two heaps")
def middles(numbers: list[int]) -> int:
    seen: list[int] = []
    total = 0
    for number in numbers:
        seen.append(number)
        total += _middle(seen)
    return total


@savable("queue of the greatest")
def windows(numbers: list[int]) -> int:
    wide = len(numbers) // 2
    return sum(max(numbers[start : start + wide]) for start in range(len(numbers) - wide))


def _total(numbers: list[int]) -> int:
    total = 0
    for number in numbers:
        total += number
    return total


@savable("Fenwick tree, or one sum")
def sums_of_changing(numbers: list[int]) -> int:
    held = list(numbers)
    most = 0
    for place in range(len(held)):
        held[place] //= 2
        most = max(most, _total(held))
    return most


# What needs all of it, each time.


def _value(factors: list[int], at_: int) -> int:
    total = 0
    for factor in factors:
        total = (total * at_ + factor) % 1_000_003
    return total


@needed("each factor of a polynomial changes its value at every point")
def polynomial(numbers: list[int]) -> int:
    return sum(_value(numbers, number) for number in numbers)


def _wave(numbers: list[int], at_: float) -> float:
    total = 0.0
    for number in numbers:
        total += math.sin(number * at_)
    return total


@needed("waves of as many lengths as there are numbers")
def waves(numbers: list[int]) -> float:
    return max(_wave(numbers, place / 7 + 0.1) for place in range(len(numbers)))


def _mixed(numbers: list[int], seed: int) -> int:
    state = seed
    for number in numbers:
        state = (state ^ number) * 0x5BD1E995 & 0xFFFFFFFF
        state ^= state >> 15
    return state


@needed("a checksum mixes the seed with each number in turn")
def checksums(numbers: list[int]) -> int:
    return min(_mixed(numbers, seed) for seed in range(len(numbers)))


def _scaled(numbers: list[int], by: int) -> list[int]:
    return [number * by for number in numbers]


@needed("the result has as many numbers")
def scaled(numbers: list[int]) -> int:
    return sum(_scaled(numbers, by)[-1] for by in range(len(numbers)))


def _written(numbers: list[int], into: list[int], by: int) -> None:
    for place, number in enumerate(numbers):
        into[place] += number * by


@needed("as many numbers are changed")
def written(numbers: list[int]) -> int:
    into = [0] * len(numbers)
    for by in range(len(numbers)):
        _written(numbers, into, by)
    return into[-1]


def _dot(row: list[int], column: list[int]) -> int:
    total = 0
    for one, other in zip(row, column):
        total += one * other
    return total


def _table(n: int) -> list[list[int]]:
    return [[(by * 7919 + place * 104_729) ** 2 % 10_007 for place in range(n)] for by in range(n)]


@needed("the other factor is as long")
def product(numbers: list[int]) -> int:
    return sum(_dot(numbers, row) for row in _table(len(numbers)))


@needed("the other factor is as long, and the loop is in the function itself")
def product_in_one(numbers: list[int]) -> int:
    most = 0
    for row in _table(len(numbers)):
        total = 0
        for place, number in enumerate(numbers):
            total += number * row[place]
        most = max(most, total)
    return most


@needed("each pair is another result")
def pairs(numbers: list[int]) -> int:
    held = []
    for one in numbers:
        for other in numbers:
            held.append(one * other)
    return held[-1]


def _agreeing(numbers: list[int], with_: int) -> int:
    most = 0
    for number in numbers:
        most = max(most, 32 - (number ^ with_).bit_count())
    return most


@needed("no way is known to find the nearest of many numbers by their bits much quicker")
def nearest_by_bits(numbers: list[int]) -> int:
    return sum(_agreeing(numbers, number * 31 % 9973) for number in numbers)


@needed("it is gone through three times, on any input")
def three_times(numbers: list[int]) -> int:
    return sum(_less(numbers, than) for than in (100, 1000, 5000))


def _first_large(numbers: list[int], from_: int) -> int:
    for number in numbers:
        if number > from_:
            return number
    return -1


@needed("the first few answer each")
def ends_early(numbers: list[int]) -> int:
    return sum(_first_large(numbers, number // 100) for number in numbers)


def _numbers(n: int) -> list[int]:
    return [place * 7919 % 10_007 + 1 for place in range(n)]


if __name__ == "__main__":
    main(TOLD)
