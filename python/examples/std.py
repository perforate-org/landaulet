"""Python's standard collections, whose costs landaulet brings along:

    PYTHONPATH=python landaulet measure --record crates/cli/costs/python.json -- \\
        python3 python/examples/std.py
"""

from __future__ import annotations

import bisect
import heapq
import random
from collections import deque

from landaulet import Bench, Declared, Inputs, Suite, doubling


def _keys(n: int) -> list[int]:
    rng = random.Random(1)
    return [rng.randrange(1 << 48) for _ in range(n)]


def _sorted_keys(n: int) -> list[int]:
    return sorted(_keys(n))


def _list_append(xs: list[int], key: int) -> None:
    xs.append(key)


def _list_pop(xs: list[int]) -> int:
    return xs.pop()


def _list_insert(xs: list[int], key: int) -> None:
    xs.insert(0, key)


def _list_pop_front(xs: list[int]) -> int:
    return xs.pop(0)


def _list_contains(xs: list[int], key: int) -> bool:
    return key in xs


def _list_sort(xs: list[int], _orig: list[int]) -> None:
    xs.sort()


def _list_reverse(xs: list[int]) -> None:
    xs.reverse()


def _list_copy(xs: list[int]) -> list[int]:
    return xs.copy()


def _deque_append(dq: deque[int], key: int) -> None:
    dq.append(key)


def _deque_popleft(dq: deque[int]) -> int:
    return dq.popleft()


def _dict_get(table: dict[int, int], keys: list[int], cursor: list[int]) -> int | None:
    return table.get(keys[cursor[0]])


def _dict_set(table: dict[int, int], keys: list[int], cursor: list[int]) -> None:
    table[keys[cursor[0]]] = 1


def _set_add(items: set[int], keys: list[int], cursor: list[int]) -> None:
    items.add(keys[cursor[0]])


def _set_contains(items: set[int], keys: list[int], cursor: list[int]) -> bool:
    return keys[cursor[0]] in items


def _bisect_left(xs: list[int], keys: list[int], cursor: list[int]) -> int:
    return bisect.bisect_left(xs, keys[cursor[0]])


def _heappush(heap: list[int], counter: list[int]) -> None:
    counter[0] -= 1
    heapq.heappush(heap, counter[0])


def _heappop(heap: list[int]) -> int:
    return heapq.heappop(heap)


def _advance(keys: list[int], cursor: list[int]) -> None:
    cursor[0] = (cursor[0] + 7919) % len(keys)


def _list_with_room(n: int, slack: int = 256) -> list[int]:
    xs = _keys(n + slack)
    del xs[n:]
    return xs


def _add_list_benches(suite: Suite) -> None:
    sizes = doubling("n", 512, 8192)
    suite.add(
        Bench(
            _list_append,
            Inputs(sizes, lambda n: (_list_with_room(n), 0)),
            declared=Declared("list.append", "1"),
            rounds=64,
        )
    )
    suite.add(
        Bench(
            _list_pop,
            Inputs(sizes, lambda n: (_keys(n),)),
            declared=Declared("list.pop", "1"),
            rounds=64,
        )
    )
    suite.add(
        Bench(
            _list_insert,
            Inputs(sizes, lambda n: (_list_with_room(n), 0)),
            declared=Declared("list.insert", "n"),
            rounds=16,
        )
    )
    suite.add(
        Bench(
            _list_pop_front,
            Inputs(sizes, lambda n: (_keys(n),)),
            declared=Declared("list.pop_front", "n"),
            rounds=16,
        )
    )
    suite.add(
        Bench(
            _list_contains,
            Inputs(sizes, lambda n: (_keys(n), -1)),
            declared=Declared("list.contains", "n"),
            rounds=16,
        )
    )
    suite.add(
        Bench(
            _list_sort,
            Inputs(doubling("n", 128, 2048), lambda n: (orig := _keys(n), list(orig))),
            declared=Declared("list.sort", "n * log(n)"),
            fresh=lambda xs, orig: xs.__setitem__(slice(None), orig),
            rounds=8,
        )
    )
    suite.add(
        Bench(
            _list_reverse,
            Inputs(sizes, lambda n: (_keys(n),)),
            declared=Declared("list.reverse", "n"),
            rounds=16,
        )
    )
    suite.add(
        Bench(
            _list_copy,
            Inputs(sizes, lambda n: (_keys(n),)),
            declared=Declared("list.copy", "n"),
            rounds=16,
        )
    )


def _dict_input(n: int) -> tuple[dict[int, int], list[int], list[int]]:
    keys = _keys(n)
    return {k: i for i, k in enumerate(keys)}, keys, [0]


def _set_input(n: int) -> tuple[set[int], list[int], list[int]]:
    keys = _keys(n)
    return set(keys), keys, [0]


def _heap_input(n: int) -> list[int]:
    heap = [k + 1 for k in _keys(n + 256)]
    del heap[n:]
    heapq.heapify(heap)
    return heap


def _add_collection_benches(suite: Suite) -> None:
    sizes = doubling("n", 512, 8192)
    log_sizes = doubling("n", 512, 32768)
    suite.add(
        Bench(
            _deque_append,
            Inputs(sizes, lambda n: (deque(_keys(n)), 0)),
            declared=Declared("deque.append", "1"),
            rounds=64,
        )
    )
    suite.add(
        Bench(
            _deque_popleft,
            Inputs(sizes, lambda n: (deque(_keys(n)),)),
            declared=Declared("deque.popleft", "1"),
            rounds=64,
        )
    )
    suite.add(
        Bench(
            _dict_get,
            Inputs(sizes, _dict_input),
            declared=Declared("dict.get", "expected: 1"),
            fresh=lambda _table, keys, cursor: _advance(keys, cursor),
            rounds=256,
        )
    )
    suite.add(
        Bench(
            _dict_set,
            Inputs(sizes, _dict_input),
            declared=Declared("dict.set", "expected: 1"),
            fresh=lambda _table, keys, cursor: _advance(keys, cursor),
            rounds=256,
        )
    )
    suite.add(
        Bench(
            _set_add,
            Inputs(sizes, _set_input),
            declared=Declared("set.add", "expected: 1"),
            fresh=lambda _items, keys, cursor: _advance(keys, cursor),
            rounds=256,
        )
    )
    suite.add(
        Bench(
            _set_contains,
            Inputs(sizes, _set_input),
            declared=Declared("set.contains", "expected: 1"),
            fresh=lambda _items, keys, cursor: _advance(keys, cursor),
            rounds=512,
        )
    )
    suite.add(
        Bench(
            _bisect_left,
            Inputs(log_sizes, lambda n: (_sorted_keys(n), _keys(n), [0])),
            declared=Declared("bisect.bisect_left", "log(n)"),
            fresh=lambda _xs, keys, cursor: _advance(keys, cursor),
            rounds=64,
        )
    )
    suite.add(
        Bench(
            _heappush,
            Inputs(log_sizes, lambda n: (_heap_input(n), [0])),
            declared=Declared("heapq.heappush", "log(n)"),
            rounds=32,
        )
    )
    suite.add(
        Bench(
            _heappop,
            Inputs(log_sizes, lambda n: (_heap_input(n),)),
            declared=Declared("heapq.heappop", "log(n)"),
            rounds=32,
        )
    )


def build_suite() -> Suite:
    suite = Suite()
    _add_list_benches(suite)
    _add_collection_benches(suite)
    return suite


if __name__ == "__main__":
    build_suite().main()
