"""Functions that cost more than they declare on some inputs, though not on those that they are measured
on, and others that never do. ``@beaten`` and ``@holds`` say here which is which, for the test in
``crates/cli/tests/adversaries.rs``. Landaulet is not told.

    PYTHONPATH=python landaulet measure --search --backend driver -- \\
        python3 python/examples/adversaries.py
"""

from __future__ import annotations

import random
from collections.abc import Callable
from typing import Any

from landaulet import Bench, Inputs, Suite, by, cost, doubling

_SUITE = Suite()
Function = Callable[..., Any]


_DRAW = random.Random(0)


def _numbers(n: int) -> tuple[list[int]]:
    _DRAW.seed(n)
    return ([_DRAW.randrange(1 << 20) for _ in range(n)],)


def _shuffle(*arguments: Any) -> None:
    """Many calls, each on another order, so that no single one makes the average jump."""
    if isinstance(arguments[0], list):
        _DRAW.shuffle(arguments[0])


def _text(n: int, seed: int = 0) -> str:
    draw = random.Random(n + seed)
    return "".join(draw.choice("abcd") for _ in range(n))


ONE = Inputs(doubling("n", 16, 256), _numbers)
TEXT = Inputs(doubling("n", 16, 256), lambda n: (_text(n),))
TEXTS = Inputs(
    by(doubling("t", 64, 256), doubling("p", 2, 16)), lambda t, p: (_text(t), _text(p, 9))
)


def _measured(inputs: Inputs) -> Callable[[Function], Function]:
    fresh = _shuffle if inputs is ONE else lambda *_: None

    def add(function: Function) -> Function:
        _SUITE.add(Bench(function, inputs, fresh=fresh, rounds=32))
        return function

    return add


def beaten(inputs: Inputs) -> Callable[[Function], Function]:
    return _measured(inputs)


def holds(inputs: Inputs) -> Callable[[Function], Function]:
    return _measured(inputs)


def _partition(xs: list[int], low: int, high: int, pivot: int) -> int:
    xs[pivot], xs[high] = xs[high], xs[pivot]
    value, place = xs[high], low
    for at in range(low, high):
        if xs[at] < value:
            xs[place], xs[at] = xs[at], xs[place]
            place += 1
    xs[place], xs[high] = xs[high], xs[place]
    return place


def _quicksort(xs: list[int], pick: Callable[[list[int], int, int], int]) -> list[int]:
    xs = xs[:]
    parts = [(0, len(xs) - 1)]
    while parts:
        low, high = parts.pop()
        if low < high:
            place = _partition(xs, low, high, pick(xs, low, high))
            parts += [(low, place - 1), (place + 1, high)]
    return xs


def _split(xs: list[int], pick: Callable[[list[int]], int]) -> list[int]:
    if len(xs) < 2:
        return xs
    pivot = pick(xs)
    less = [x for x in xs if x < pivot]
    more = [x for x in xs if x > pivot]
    return _split(less, pick) + [x for x in xs if x == pivot] + _split(more, pick)


def _median(xs: list[int]) -> int:
    return sorted((xs[0], xs[len(xs) // 2], xs[-1]))[1]


@beaten(ONE)
@cost("n * log(n)")
def quicksort_by_the_first(xs: list[int]) -> list[int]:
    return _quicksort(xs, lambda _, low, high: low)


@beaten(ONE)
@cost("n * log(n)")
def quicksort_by_the_middle(xs: list[int]) -> list[int]:
    """Only the same value again and again makes this one slow at once."""
    return _quicksort(xs, lambda _, low, high: (low + high) // 2)


@beaten(ONE)
@cost("n * log(n)")
def three_way_quicksort_by_the_first(xs: list[int]) -> list[int]:
    return _split(xs, lambda xs: xs[0])


@beaten(ONE)
@cost("n * log(n)")
def three_way_quicksort_by_the_middle(xs: list[int]) -> list[int]:
    return _split(xs, lambda xs: xs[len(xs) // 2])


@beaten(ONE)
@cost("n * log(n)")
def three_way_quicksort_by_the_median(xs: list[int]) -> list[int]:
    return _split(xs, _median)


@beaten(ONE)
@cost("n * log(n)")
def tree_insert(xs: list[int]) -> None:
    """Into a search tree that nothing balances."""
    below: list[list[int]] = [[0, 0]]
    for new, x in enumerate(xs[1:], 1):
        at = 0
        while (after := below[at][x < xs[at]]) != 0:
            at = after
        below[at][x < xs[at]] = new
        below.append([0, 0])


@beaten(TEXTS)
@cost("t")
def find(text: str, word: str) -> int:
    for at in range(len(text) - len(word) + 1):
        same = 0
        while same < len(word) and text[at + same] == word[same]:
            same += 1
        if same == len(word):
            return at
    return -1


@beaten(ONE)
@cost("n")
def count_different(xs: list[int]) -> int:
    """With a hash table that never grows, by the lowest bits."""
    table: list[list[int]] = [[] for _ in range(1024)]
    for x in xs:
        chain = table[x % 1024]
        for other in chain:
            if other == x:
                break
        else:
            chain.append(x)
    return sum(map(len, table))


@beaten(ONE)
@cost("n * log(n)")
def spans(xs: list[int]) -> list[int]:
    """For each, how many right before it are no greater."""
    result = []
    for at, x in enumerate(xs):
        before = at - 1
        while before >= 0 and xs[before] <= x:
            before -= 1
        result.append(at - before)
    return result


@beaten(TEXT)
@cost("n")
def longest_palindrome(text: str) -> int:
    best = 0
    for middle in range(len(text)):
        reach = 1
        while (
            middle - reach >= 0
            and middle + reach < len(text)
            and text[middle - reach] == text[middle + reach]
        ):
            reach += 1
        best = max(best, 2 * reach - 1)
    return best


@beaten(ONE)
@cost("n")
def median(xs: list[int]) -> int:
    """By splitting at the middle one, on one side only."""
    xs = xs[:]
    want, low, high = len(xs) // 2, 0, len(xs) - 1
    while low < high:
        place = _partition(xs, low, high, (low + high) // 2)
        if place == want:
            break
        if place < want:
            low = place + 1
        else:
            high = place - 1
    return xs[want]


@holds(ONE)
@cost("n * log(n)")
def merge_sort(xs: list[int]) -> list[int]:
    if len(xs) < 2:
        return xs
    left, right = merge_sort(xs[: len(xs) // 2]), merge_sort(xs[len(xs) // 2 :])
    merged, i, j = [], 0, 0
    while i < len(left) and j < len(right):
        if left[i] <= right[j]:
            merged.append(left[i])
            i += 1
        else:
            merged.append(right[j])
            j += 1
    return merged + left[i:] + right[j:]


@holds(ONE)
@cost("n * log(n)")
def heap_sort(xs: list[int]) -> list[int]:
    xs = xs[:]

    def sink(at: int, end: int) -> None:
        while 2 * at + 1 < end:
            child = 2 * at + 1
            if child + 1 < end and xs[child + 1] > xs[child]:
                child += 1
            if xs[at] >= xs[child]:
                return
            xs[at], xs[child] = xs[child], xs[at]
            at = child

    for at in reversed(range(len(xs) // 2)):
        sink(at, len(xs))
    for end in reversed(range(1, len(xs))):
        xs[0], xs[end] = xs[end], xs[0]
        sink(0, end)
    return xs


@holds(ONE)
@cost("n^2")
def insertion_sort(xs: list[int]) -> list[int]:
    xs = xs[:]
    for at in range(1, len(xs)):
        while at and xs[at - 1] > xs[at]:
            xs[at - 1], xs[at] = xs[at], xs[at - 1]
            at -= 1
    return xs


@holds(TEXTS)
@cost("t + p")
def find_by_borders(text: str, word: str) -> int:
    """Knuth, Morris and Pratt's way."""
    borders, border = [0], 0
    for at, letter in enumerate(word + "\0" + text):
        if at == 0:
            continue
        whole = word if at < len(word) else word + "\0" + text[: at - len(word)]
        while border and whole[border] != letter:
            border = borders[border - 1]
        border += whole[border] == letter
        borders.append(border)
        if border == len(word):
            return at - 2 * len(word)
    return -1


@holds(ONE)
@cost("n")
def next_greater(xs: list[int]) -> list[int]:
    """Each is put on the stack once and taken off once."""
    result, waiting = [-1] * len(xs), []
    for at, x in enumerate(xs):
        while waiting and xs[waiting[-1]] < x:
            result[waiting.pop()] = at
        waiting.append(at)
    return result


@holds(ONE)
@cost("n")
def best_sum(xs: list[int]) -> int:
    best = here = 0
    for x in xs:
        here = max(here + x - (1 << 19), 0)
        best = max(best, here)
    return best


@holds(Inputs(doubling("n", 16, 1024), lambda n: (list(range(0, 3 * n, 3)), 3 * (n // 3))))
@cost("log(n)")
def search_by_halves(xs: list[int], key: int) -> bool:
    """Needs its input sorted: another one shows nothing."""
    low, high = 0, len(xs)
    while low < high:
        middle = (low + high) // 2
        if xs[middle] < key:
            low = middle + 1
        else:
            high = middle
    return low < len(xs) and xs[low] == key


if __name__ == "__main__":
    _SUITE.main()
