"""More functions like those of `rescans.py`, some of them written after what landaulet looks for was
settled, to see how it does on what it was not made for.

    PYTHONPATH=python landaulet measure --backend driver -- python3 python/examples/rescans_more.py
"""

from __future__ import annotations

import math
import random
from bisect import bisect_left

from rescans import Told, main

TOLD = Told()
savable, needed = TOLD.savable, TOLD.needed


@savable("hash")
def join(numbers: list[int]) -> int:
    pairs = [(number + 1, number) for number in numbers]
    joined = []
    for one in numbers:
        for key, value in pairs:
            if key == one:
                joined.append((one, value))
    return len(joined)


@savable("keep the keys")
def keys_again(numbers: list[int]) -> int:
    items = [(number, number) for number in sorted(numbers)]
    total = 0
    for number in numbers:
        keys = [key for key, _ in items]
        total += bisect_left(keys, number)
    return total


@savable("hash")
def search_while(numbers: list[int]) -> int:
    total = 0
    for number in numbers:
        place = 0
        while place < len(numbers) and numbers[place] != number + 1:
            place += 1
        total += place
    return total


@savable("sort")
def ranks_by_place(numbers: list[int]) -> int:
    total = 0
    for one in range(len(numbers)):
        for other in range(len(numbers)):
            if numbers[other] < numbers[one]:
                total += 1
    return total


@savable("prefix sums")
def sums_from_start(numbers: list[int]) -> int:
    most = 0
    for end in range(len(numbers)):
        most = max(most, sum(numbers[:end]))
    return most


def _find(text: str, part: str) -> int:
    return text.find(part)


@savable("index of the text")
def parts_of_text(numbers: list[int]) -> int:
    text = "".join(f"{number:05}" for number in numbers)
    return sum(_find(text, f"{number:04}#") for number in numbers)


@savable("hash")
def two_that_add_up(numbers: list[int]) -> int:
    count = 0
    for at_, one in enumerate(numbers):
        for other in numbers[at_ + 1 :]:
            if one + other == 9000:
                count += 1
    return count


@savable("hash")
def words_seen(numbers: list[int]) -> int:
    seen = ""
    for number in numbers:
        word = f"{number:05};"
        if word not in seen:
            seen += word
    return len(seen)


class _Graph:
    def __init__(self, edges: list[tuple[int, int]]) -> None:
        self.edges = edges

    def after(self, node: int) -> list[int]:
        return [to for from_, to in self.edges if from_ == node]


@savable("hash")
def edges_of_nodes(numbers: list[int]) -> int:
    graph = _Graph([(at_, number % len(numbers)) for at_, number in enumerate(numbers)])
    return sum(len(graph.after(node)) for node in range(len(numbers)))


@savable("heap")
def selection_sort(numbers: list[int]) -> int:
    """Python goes through it, asking for each element by a function of its own."""
    left = list(numbers)
    for at_ in range(len(left)):
        least = min(range(at_, len(left)), key=left.__getitem__)
        left[at_], left[least] = left[least], left[at_]
    return left[0]


@needed("another row each time")
def warmth(numbers: list[int]) -> float:
    now = [float(number) for number in numbers]
    for _ in numbers:
        now = [(now[at_ - 1] + now[at_]) / 2 for at_ in range(len(now))]
    return now[0]


@needed("another row each time")
def knapsack(numbers: list[int]) -> int:
    most = len(numbers)
    best = [0] * (most + 1)
    for number in numbers:
        weight = number % 7 + 1
        for left in range(most, weight - 1, -1):
            best[left] = max(best[left], best[left - weight] + number)
    return best[most]


@needed("another row each time")
def changes_between(numbers: list[int]) -> int:
    one, other = [number % 4 for number in numbers], [number % 5 for number in numbers]
    row = list(range(len(other) + 1))
    for at_, letter in enumerate(one):
        following = [at_ + 1]
        for place, its in enumerate(other):
            step = row[place] + (letter != its)
            following.append(min(following[-1] + 1, row[place + 1] + 1, step))
        row = following
    return row[-1]


@needed("the other factor is as long, though it only says yes or no")
def yes_or_no_product(numbers: list[int]) -> int:
    some = random.Random(1)
    table = [[some.randrange(2) for _ in numbers] for _ in numbers]
    total = 0
    for row in table:
        for one, other in zip(row, numbers):
            total += one * other
    return total


@needed("halves what is left")
def by_halves(numbers: list[int]) -> int:
    ordered = sorted(numbers)
    total = 0
    for number in numbers:
        low, high = 0, len(ordered)
        while low < high:
            middle = (low + high) // 2
            if ordered[middle] < number:
                low = middle + 1
            else:
                high = middle
        total += low
    return total


def _common(numbers: list[int], with_: int) -> int:
    total = 0
    for number in numbers:
        total += math.gcd(number, with_)
    return total


@needed("no way is known that is worth the trouble")
def common_divisors(numbers: list[int]) -> int:
    return max(_common(numbers, number) for number in numbers)


# From here on, what was written after all else was settled.


@savable("hash")
def orders(numbers: list[int]) -> int:
    customers = [{"number": number, "city": number % 9} for number in numbers]
    total = 0
    for number in numbers:
        customer = next(it for it in customers if it["number"] == number)
        total += customer["city"]
    return total


@savable("hash")
def filtered(numbers: list[int]) -> int:
    """Python goes through it, calling a function for each element."""
    seen: list[int] = []
    for number in numbers:
        if not list(filter(lambda other: other == number, seen)):  # noqa: B023
            seen.append(number)
    return len(seen)


@savable("hash by the letters in order")
def anagrams(numbers: list[int]) -> int:
    words = [str(number) for number in numbers]
    total = 0
    for word in words:
        for other in words:
            if sorted(word) == sorted(other):
                total += 1
    return total


@savable("sort once")
def sorted_each_time(numbers: list[int]) -> int:
    picked = []
    for place in range(len(numbers)):
        ordered = sorted(numbers)
        picked.append(ordered[place])
    return picked[-1]


class _Store:
    def __init__(self) -> None:
        self.items: list[tuple[int, int]] = []

    def add(self, name: int, count: int) -> None:
        for place, (its, held) in enumerate(self.items):
            if its == name:
                self.items[place] = (name, held + count)
                return
        self.items.append((name, count))


@savable("hash")
def inventory(numbers: list[int]) -> int:
    store = _Store()
    for number in numbers:
        store.add(number, 1)
    return len(store.items)


@savable("heap")
def sorted_queue(numbers: list[int]) -> int:
    left = list(numbers)
    total = 0
    while left:
        left.sort()
        total += left.pop(0)
        if left and total % 3 == 0:
            left[-1] += 1
    return total


@savable("keep the count")
def growing_text(numbers: list[int]) -> int:
    text = ""
    total = 0
    for number in numbers:
        text += f"{number},"
        total += text.count("7,")
    return total


@savable("hash the other way around")
def dependents(numbers: list[int]) -> int:
    needs = {at_: [number % len(numbers)] for at_, number in enumerate(numbers)}
    return max(
        len([name for name, its in needs.items() if wanted in its])
        for wanted in range(len(numbers))
    )


@savable("sort")
def closest_pair(numbers: list[int]) -> int:
    best = 10**9
    for one in range(len(numbers)):
        for other in range(one + 1, len(numbers)):
            best = min(best, abs(numbers[one] - numbers[other]))
    return best


def _rate(rates: list[tuple[int, int]], day: int) -> int:
    last = 0
    for from_, rate in rates:
        if from_ > day:
            break
        last = rate
    return last


@savable("search by halves")
def rates_of_days(numbers: list[int]) -> int:
    rates = [(at_ * 10, number) for at_, number in enumerate(numbers)]
    return sum(_rate(rates, len(rates) * 10 - 1 - at_) for at_ in range(len(rates)))


@needed("each step goes by the one before")
def shortest_ways(numbers: list[int]) -> int:
    nodes = range(len(numbers) // 4)
    ways = [[numbers[one * other % len(numbers)] for other in nodes] for one in nodes]
    for over in nodes:
        for one in nodes:
            for other in nodes:
                way = ways[one][over] + ways[over][other]
                if way < ways[one][other]:
                    ways[one][other] = way
    return ways[0][-1]


@needed("as many numbers are changed")
def convolution(numbers: list[int]) -> int:
    some = random.Random(3)
    by = [some.randrange(99) for _ in numbers]
    total = [0] * (2 * len(numbers))
    for place, number in enumerate(numbers):
        for other, factor in enumerate(by):
            total[place + other] += number * factor
    return total[5]


@needed("goes on in larger steps")
def primes(numbers: list[int]) -> int:
    end = len(numbers) * 4
    is_prime = [True] * end
    for number in range(2, end):
        if is_prime[number]:
            for multiple in range(number * number, end, number):
                is_prime[multiple] = False
    return sum(is_prime)


@needed("other parts each time")
def merge_sort(numbers: list[int]) -> int:
    def in_order(part: list[int]) -> list[int]:
        if len(part) < 2:
            return part
        middle = len(part) // 2
        one, other = in_order(part[:middle]), in_order(part[middle:])
        merged = []
        while one and other:
            merged.append((one if one[-1] > other[-1] else other).pop())
        return one + other + merged[::-1]

    return in_order(numbers)[0]


@needed("another row each time")
def common_letters(numbers: list[int]) -> int:
    one, other = [number % 11 for number in numbers], [number * 3 % 11 for number in numbers]
    row = [0] * (len(other) + 1)
    for letter in one:
        following = [0]
        for place, its in enumerate(other):
            same = row[place] + 1 if its == letter else max(row[place + 1], following[place])
            following.append(same)
        row = following
    return row[-1]


@needed("eight times, on any input")
def main_direction(numbers: list[int]) -> float:
    some = random.Random(2)
    table = [[some.random() for _ in numbers] for _ in numbers]
    now = [1.0] * len(numbers)
    for _ in range(8):
        now = [sum(one * other for one, other in zip(row, now)) for row in table]
        most = max(now)
        now = [it / most for it in now]
    return now[0]


def _score(numbers: list[int], of: int) -> int:
    state = 0
    for number in numbers:
        state = (state ^ number) * 31 % 65_521 + of
    return state


@needed("a checksum mixes what is asked for with each number in turn")
def scores(numbers: list[int]) -> int:
    return max(_score(numbers, number) for number in numbers)


if __name__ == "__main__":
    main(TOLD)
