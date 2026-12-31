"""More functions like those in ``adversaries.py``, written after the search was made and to see how it
does on what it was not made for.

    PYTHONPATH=python landaulet measure --search --backend driver -- \\
        python3 python/examples/adversaries_more.py
"""

from __future__ import annotations

import random
from collections.abc import Callable
from typing import Any

from landaulet import Bench, Inputs, Suite, cost, doubling

_SUITE = Suite()
_DRAW = random.Random(0)
Function = Callable[..., Any]


def _numbers(n: int, below: int = 1 << 20) -> list[int]:
    _DRAW.seed(n)
    return [_DRAW.randrange(below) for _ in range(n)]


def _words(n: int) -> str:
    _DRAW.seed(n)
    return "".join(_DRAW.choice("abcd") for _ in range(n))


def _shuffle(values: Any, *_: Any) -> None:
    if isinstance(values, list):
        _DRAW.shuffle(values)


SIZES = doubling("n", 16, 256)
NUMBERS = Inputs(SIZES, lambda n: (_numbers(n),))
SHARES = Inputs(SIZES, lambda n: ([x / (1 << 20) for x in _numbers(n)],))
PAIRS = Inputs(SIZES, lambda n: (list(zip(_numbers(n, n), _numbers(n + 1, n + 1))), n + 1))
POINTS = Inputs(SIZES, lambda n: (list(zip(_numbers(n), _numbers(n + 1))),))
TEXT = Inputs(SIZES, lambda n: (_words(n),))
TEXT_AND_WORD = Inputs(SIZES, lambda n: (_words(n), _words(n // 4)))


def _measured(inputs: Inputs) -> Callable[[Function], Function]:
    def add(function: Function) -> Function:
        _SUITE.add(Bench(function, inputs, fresh=_shuffle, rounds=32))
        return function

    return add


def beaten(inputs: Inputs) -> Callable[[Function], Function]:
    return _measured(inputs)


def holds(inputs: Inputs) -> Callable[[Function], Function]:
    return _measured(inputs)


@beaten(SHARES)
@cost("n")
def bucket_sort(xs: list[float]) -> list[float]:
    """As many buckets as numbers between 0 and 1, each sorted by insertion."""
    buckets: list[list[float]] = [[] for _ in xs]
    for x in xs:
        bucket = buckets[int(x * len(xs))]
        at = len(bucket)
        bucket.append(x)
        while at and bucket[at - 1] > x:
            bucket[at] = bucket[at - 1]
            at -= 1
        bucket[at] = x
    return [x for bucket in buckets for x in bucket]


@beaten(PAIRS)
@cost("n * log(n)")
def join_all(pairs: list[tuple[int, int]], count: int) -> list[int]:
    """Disjoint sets without a rank and without shortening the paths."""
    above = list(range(count))

    def top(at: int) -> int:
        while above[at] != at:
            at = above[at]
        return at

    for a, b in pairs:
        above[top(a)] = top(b)
    return above


@beaten(POINTS)
@cost("n * log(n)")
def wrap(points: list[tuple[int, int]]) -> int:
    """The convex hull by Jarvis's way: slow where all points are on it."""
    start = here = min(points)
    size = 0
    while True:
        size += 1
        after = points[0]
        for point in points:
            turn = (after[0] - here[0]) * (point[1] - here[1])
            turn -= (after[1] - here[1]) * (point[0] - here[0])
            if after == here or turn < 0:
                after = point
        here = after
        if here == start or size > len(points):
            return size


@beaten(TEXT)
@cost("n * log(n)")
def suffixes(text: str) -> list[int]:
    """Sorted by merging, each two compared letter by letter."""

    def before(a: int, b: int) -> bool:
        while max(a, b) < len(text) and text[a] == text[b]:
            a, b = a + 1, b + 1
        return b < len(text) and (a >= len(text) or text[a] < text[b])

    def order(places: list[int]) -> list[int]:
        if len(places) < 2:
            return places
        left, right = order(places[::2]), order(places[1::2])
        merged = []
        while left and right:
            merged.append((left if before(left[-1], right[-1]) else right).pop(0 - 1))
        return merged[::-1] + left + right

    return order(list(range(len(text))))


@beaten(TEXT_AND_WORD)
@cost("n")
def find_by_the_last_letter(text: str, word: str) -> int:
    """Horspool's way."""
    skip = {letter: len(word) - 1 - at for at, letter in enumerate(word[:-1])}
    at = 0
    while at + len(word) <= len(text):
        same = len(word) - 1
        while same >= 0 and text[at + same] == word[same]:
            same -= 1
        if same < 0:
            return at
        at += skip.get(text[at + len(word) - 1], len(word))
    return -1


@beaten(NUMBERS)
@cost("n * log(n)")
def records_first(xs: list[int]) -> list[int]:
    """Keeps the greatest so far sorted: few in any order but one."""
    records: list[int] = []
    for x in xs:
        if not records or x > records[0]:
            records.insert(0, x)
            total = 0
            for record in records:
                total += record
    return records


@beaten(NUMBERS)
@cost("n * log(n)")
def quicksort_by_the_last_of_lists(xs: list[int]) -> list[int]:
    if not xs:
        return []
    *rest, pivot = xs
    less = [x for x in rest if x < pivot]
    more = [x for x in rest if x >= pivot]
    return (
        quicksort_by_the_last_of_lists(less) + [pivot] + quicksort_by_the_last_of_lists(more)
    )


@beaten(NUMBERS)
@cost("n * log(n)")
def rain(heights: list[int]) -> int:
    """Looks to the left for a higher one, and stops there."""
    seen = 0
    for at, height in enumerate(heights):
        left = at - 1
        while left >= 0 and heights[left] < height and at - left < len(heights):
            left -= 1
        seen += at - left if height % 2 else 0
    return seen


@holds(NUMBERS)
@cost("n * log(n)^2")
def bitonic_sort(xs: list[int]) -> list[int]:
    """Compares the same places whatever it is given."""
    xs = xs[:]
    size = 1
    while size < len(xs):
        size *= 2
    xs += [1 << 30] * (size - len(xs))
    width = 2
    while width <= size:
        step = width // 2
        while step:
            for at in range(size):
                other = at ^ step
                if other > at and (xs[at] > xs[other]) == (at & width == 0):
                    xs[at], xs[other] = xs[other], xs[at]
            step //= 2
        width *= 2
    return xs


@holds(NUMBERS)
@cost("n * log(n)")
def inversions(xs: list[int]) -> int:
    """With a Fenwick tree over the ranks."""
    ranks = {x: at for at, x in enumerate(sorted(xs), 1)}
    tree = [0] * (len(xs) + 1)
    count = 0
    for seen, x in enumerate(xs):
        at = ranks[x]
        while at:
            count -= tree[at]
            at &= at - 1
        count += seen
        at = ranks[x]
        while at < len(tree):
            tree[at] += 1
            at += at & -at
    return count


@holds(NUMBERS)
@cost("n * log(n)")
def longest_rising(xs: list[int]) -> int:
    ends: list[int] = []
    for x in xs:
        low, high = 0, len(ends)
        while low < high:
            middle = (low + high) // 2
            if ends[middle] < x:
                low = middle + 1
            else:
                high = middle
        ends[low:low + 1] = [x]
    return len(ends)


@holds(TEXT)
@cost("n")
def palindromes(text: str) -> int:
    """Manacher's way: each letter is compared once more than it moves the end."""
    letters = "|" + "|".join(text) + "|"
    reach = [0] * len(letters)
    middle = end = 0
    for at in range(len(letters)):
        if at < end:
            reach[at] = min(end - at, reach[2 * middle - at])
        low, high = at - reach[at] - 1, at + reach[at] + 1
        while low >= 0 and high < len(letters) and letters[low] == letters[high]:
            reach[at] += 1
            low, high = low - 1, high + 1
        if at + reach[at] > end:
            middle, end = at, at + reach[at]
    return sum((it + 1) // 2 for it in reach)


@holds(PAIRS)
@cost("n * log(n)")
def join_all_by_size(pairs: list[tuple[int, int]], count: int) -> list[int]:
    above, size = list(range(count)), [1] * count
    for a, b in pairs:
        while above[a] != a:
            a = above[a]
        while above[b] != b:
            b = above[b]
        if a != b:
            if size[a] > size[b]:
                a, b = b, a
            above[a] = b
            size[b] += size[a]
    return above


@holds(NUMBERS)
@cost("n^2")
def selection_sort(xs: list[int]) -> list[int]:
    xs = xs[:]
    for at in range(len(xs)):
        least = at
        for other in range(at + 1, len(xs)):
            if xs[other] < xs[least]:
                least = other
        xs[at], xs[least] = xs[least], xs[at]
    return xs


if __name__ == "__main__":
    _SUITE.main()
