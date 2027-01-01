"""More functions that ask many times about the same data, as `rescans.py` has them, for what is more than
to compare. They were written once all that is known of such questions was in place, in other words
than those that it was tried on.

    PYTHONPATH=python landaulet measure --backend driver -- python3 python/examples/rescans_asked.py
"""

from __future__ import annotations

import math

from rescans import Told, main

TOLD = Told()
savable, needed = TOLD.savable, TOLD.needed

Point = tuple[float, float]


def _points(numbers: list[int]) -> list[Point]:
    return [(number % 97, number % 89) for number in numbers]


def _nearest_shop(shops: list[Point], x: float, y: float) -> Point | None:
    found, least = None, math.inf
    for shop in shops:
        east, north = shop[0] - x, shop[1] - y
        apart = east * east + north * north
        if apart < least:
            found, least = shop, apart
    return found


@savable("Voronoi diagram")
def nearest_shops(numbers: list[int]) -> float:
    shops = _points(numbers)
    found = [_nearest_shop(shops, at_ / 3, at_ / 5) for at_ in range(len(shops))]
    return sum(shop[0] for shop in found if shop)


def _reach(stations: list[Point], x: float, y: float) -> float:
    return max(math.hypot(x - east, y - north) for east, north in stations)


@savable("farthest-point Voronoi diagram")
def reaches(numbers: list[int]) -> float:
    stations = _points(numbers)
    return min(_reach(stations, at_ / 3, at_ / 5) for at_ in range(len(stations)))


def _support(corners: list[Point], dx: float, dy: float) -> float:
    return max([dx * x + dy * y for x, y in corners])


@savable("convex hull")
def widths(numbers: list[int]) -> float:
    corners = _points(numbers)
    turns = (at_ / 9 for at_ in range(len(corners)))
    return min(_support(corners, math.cos(turn), math.sin(turn)) for turn in turns)


@savable("binary trie")
def strongest_pair(numbers: list[int]) -> int:
    most = 0
    for one in numbers:
        for other in numbers:
            if one ^ other > most:
                most = one ^ other
    return most


def _density(samples: list[int], at_: float, wide: float) -> float:
    return sum(math.exp(-((sample - at_) ** 2) / (2 * wide * wide)) for sample in samples)


@savable("fast Gauss transform")
def densest(numbers: list[int]) -> float:
    return max(_density(numbers, place * 90.0, 50.0) for place in range(len(numbers)))


def _error(readings: list[tuple[int, int]], slope: float) -> float:
    lost = 0.0
    for at_, reading in readings:
        missed = reading - slope * at_
        lost += missed**2
    return lost


@savable("sums of products")
def best_slope(numbers: list[int]) -> float:
    readings = list(enumerate(numbers))
    return min(_error(readings, step / 10) for step in range(len(numbers)))


def _cheapest(offers: list[tuple[int, int]], amount: int) -> int:
    return min(fee + each * amount for fee, each in offers)


@savable("convex hull")
def cheapest_offers(numbers: list[int]) -> int:
    offers = [(number, 9_999 - number % 313) for number in numbers]
    return sum(_cheapest(offers, amount) for amount in range(len(numbers)))


def _walk(homes: list[int], school: int) -> int:
    return sum([abs(school - home) for home in homes])


@savable("sort, prefix sums")
def best_school(numbers: list[int]) -> int:
    return min(_walk(numbers, place * 50) for place in range(len(numbers)))


def _fans(likes: list[tuple[int, ...]], what: int) -> int:
    count = 0
    for liked in likes:
        if what in liked:
            count += 1
    return count


@savable("inverted index")
def best_liked(numbers: list[int]) -> int:
    likes = [(number % 71, number % 73) for number in numbers]
    return max(_fans(likes, what) for what in range(len(numbers)))


def _clipped(numbers: list[int], most: int) -> int:
    return sum(min(number, most) for number in numbers)


@savable("sort, prefix sums")
def clipped(numbers: list[int]) -> int:
    return sum(_clipped(numbers, place * 90) for place in range(len(numbers)))


def _most_alike(codes: list[int], code: int) -> int:
    return min((code ^ other).bit_count() for other in codes)


@needed("the nearest by bits")
def alike(numbers: list[int]) -> int:
    codes = [number * 0x9E3779B97F4A7C15 % 2**64 for number in numbers]
    return max(_most_alike(codes, number * 0xBF58476D1CE4E5B9 % 2**64) for number in numbers)


def _nearest_colour(colours: list[tuple[int, ...]], wanted: tuple[int, ...]) -> float:
    return min(math.dist(colour, wanted) for colour in colours)


@needed("the nearest of vectors of many numbers")
def colours(numbers: list[int]) -> float:
    def made(number: int) -> tuple[int, ...]:
        return tuple(number * by % 251 for by in range(3, 11))

    held = [made(number) for number in numbers]
    return sum(_nearest_colour(held, made(number + 1)) for number in numbers)


def _settled(steps: list[int], start: float) -> float:
    at_ = start
    for step in steps:
        at_ = math.sin(at_) + step
    return at_


@needed("each step goes by the one before")
def settled(numbers: list[int]) -> float:
    return max(_settled(numbers, place / 7) for place in range(len(numbers)))


def _shared(numbers: list[int], with_: int) -> int:
    total = 0
    for number in numbers:
        total += (number * with_ % 8191) ** 2 % 127
    return total


@needed("no way is known")
def shared(numbers: list[int]) -> int:
    return sum(_shared(numbers, number) for number in numbers)


if __name__ == "__main__":
    main(TOLD)
