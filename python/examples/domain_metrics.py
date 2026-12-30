"""Example verifying memory usage, serialized message size, and SQLite query count:

    PYTHONPATH=python landaulet measure --backend driver -- \\
        python3 python/examples/domain_metrics.py
"""

from __future__ import annotations

import json
import sqlite3

from landaulet import Bench, Inputs, Suite, cost, doubling, record, track_memory


@cost("n, space: n, metric(message_bytes): n")
def encode_batch(items: list[dict[str, int]]) -> bytes:
    with track_memory("space"):
        payload = json.dumps(items).encode("utf-8")
    record("message_bytes", len(payload))
    return payload


@cost("n, metric(queries): 1, metric(wire_bytes): n")
def fetch_orders_batched(conn: sqlite3.Connection, ids: list[int]) -> list[tuple[int, str]]:
    placeholders = ",".join("?" for _ in ids)
    record("queries", 1)
    rows = conn.execute(
        f"SELECT id, label FROM orders WHERE id IN ({placeholders})",
        ids,
    ).fetchall()
    record("wire_bytes", sum(len(label) + 8 for _, label in rows))
    return rows


def _make_items(n: int) -> tuple[list[dict[str, int]],]:
    return ([{"id": i, "qty": i % 7} for i in range(n)],)


def _make_db(n: int) -> tuple[sqlite3.Connection, list[int]]:
    conn = sqlite3.connect(":memory:")
    conn.execute("CREATE TABLE orders (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
    conn.executemany(
        "INSERT INTO orders (id, label) VALUES (?, ?)",
        [(i, f"item-{i:06d}") for i in range(n)],
    )
    return conn, list(range(n))


def build_suite() -> Suite:
    suite = Suite()
    sizes = doubling("n", 128, 2048)
    suite.add(Bench(encode_batch, Inputs(sizes, _make_items), rounds=4))
    suite.add(Bench(fetch_orders_batched, Inputs(sizes, _make_db), rounds=4))
    return suite


if __name__ == "__main__":
    build_suite().main()
