"""Finds round coefficients that keep many inequalities."""

from __future__ import annotations

import math
from collections.abc import Hashable
from dataclasses import dataclass
from fractions import Fraction

import numpy as np
from scipy.optimize import linprog

# The largest coefficient looked for. A bound with a larger one is of little use, and without an end
# a formula that grows too slowly takes long to rule out.
MOST = 60

# The coefficients are looked for among the multiples of 1 by these.
PARTS = (1, 2, 4, 6, 12, 60)

# From here on a number is too large to stand beside 1 in a linear program.
LARGE = 2**32


@dataclass(frozen=True)
class Row:
    """What the coefficients, each times its number, have to come to at least."""

    by: tuple[tuple[Hashable, Fraction], ...]
    least: Fraction

    @classmethod
    def of(cls, by: dict[Hashable, Fraction], least: Fraction) -> Row:
        return cls(tuple(sorted(((k, v) for k, v in by.items() if v), key=repr)), least)


class Impossible(Exception):
    """No coefficients keep all rows."""


class Unround(Exception):
    """Some do, but no round ones were found. Those at hand break some rows by a little."""

    def __init__(self, rough: dict[Hashable, Fraction]) -> None:
        super().__init__()
        self.rough = rough


class Program:
    """The rows known so far. Most are only looked at where the coefficients break them."""

    def __init__(self, names: list[Hashable], *, powers: bool) -> None:
        self._at = {name: at for at, name in enumerate(names)}
        self._powers = powers
        self._rows: list[list[int]] = []
        self._scaled: list[list[list[float]]] = []
        self._known: set[Row] = set()
        self._used: set[int] = set()

    def __contains__(self, row: Row) -> bool:
        return row in self._known

    def learn(self, row: Row, *, used: bool) -> bool:
        """Takes a row in, and tells whether it is new."""
        if row in self._known:
            return False
        self._known.add(row)
        common = math.lcm(row.least.denominator, *(by.denominator for _, by in row.by))
        whole = [0] * (len(self._at) + 1)
        for name, by in row.by:
            whole[self._at[name]] = int(by * common)
        whole[-1] = int(row.least * common)
        if used:
            self._used.add(len(self._rows))
        self._rows.append(whole)
        self._scaled.append(self._scale(whole))
        return True

    def _scale(self, row: list[int]) -> list[list[float]]:
        """What is large and what is small in a row each alone, if both are there. To ask that of both
        is more than is needed, but a 1 beside 2^64 would be lost."""
        large = [it if abs(it) > LARGE else 0 for it in row]
        parts = [row]
        if not self._powers and any(large) and large != row:
            parts = [large, [0 if abs(it) > LARGE else it for it in row]]
        return [[it / (max(map(abs, part)) or 1) for it in part] for part in parts]

    def solve(self, cost: dict[Hashable, float]) -> dict[Hashable, Fraction]:
        """The coefficients that keep every row, exactly, and cost least, or close to it."""
        costs = np.zeros(len(self._at))
        for name, by in cost.items():
            costs[self._at[name]] = by
        costs /= max(1e-9, np.abs(costs).max(initial=0))
        for _ in range(200):
            solver, best = self._best(costs)
            whole, part, broken = self._round(solver, best)
            if whole and not broken:
                return {name: Fraction(whole[at], part) for name, at in self._at.items()}
            new = set(broken[:8]) - self._used
            if not new:
                break
            self._used |= new
        raise Unround({name: _rough(best[at]) for name, at in self._at.items()})

    def _best(self, costs: np.ndarray) -> tuple[_Solver, np.ndarray]:
        """The coefficients that keep every row and cost least, as close as the solver comes."""
        while True:
            solver = _Solver(costs, self._active())
            best = solver.solve()
            if best is None:
                raise Impossible
            far = self._far(best) - self._used
            if not far:
                return solver, best
            self._used |= set(sorted(far)[:6])

    def _active(self) -> np.ndarray:
        rows = [row for it in sorted(self._used) for row in self._scaled[it]]
        return np.array(rows).reshape(-1, len(self._at) + 1)

    def _far(self, x: np.ndarray) -> set[int]:
        """The rows that these coefficients break by more than the solver lets pass."""
        owners = [at for at, rows in enumerate(self._scaled) for _ in rows]
        rows = np.array([row for rows in self._scaled for row in rows])
        broken = np.nonzero(rows[:, :-1] @ x < rows[:, -1] - 1e-7)[0]
        return {owners[at] for at in broken}

    def _round(self, solver: _Solver, best: np.ndarray) -> tuple[list[int], int, list[int]]:
        """Coefficients that are round, as multiples of a part of 1, and the rows they break. None
        if none were found."""
        for part in PARTS:
            whole = [round(it * part) for it in best]
            if not self._broken(whole, part):
                return whole, part, []
        found = [(solver.dive(best, part), part) for part in (1, 2, 6)]
        dives = [(*dive, part) for dive, part in found if dive is not None]
        if not dives:
            return [], 1, []
        # The roundest, unless another costs clearly less.
        least = min(cost for _, cost, _ in dives)
        whole, _, part = next(it for it in dives if it[1] <= least + 0.02 * abs(least) + 1e-12)
        return whole, part, self._broken(whole, part)

    def _broken(self, whole: list[int], part: int) -> list[int]:
        def holds(row: list[int]) -> bool:
            return sum(a * b for a, b in zip(row, whole) if b) >= row[-1] * part

        return [at for at, row in enumerate(self._rows) if not holds(row)]


def _rough(number: float) -> Fraction:
    return Fraction(float(number)).limit_denominator(100)


class _Solver:
    """A linear program over coefficients of any sign, where small ones are liked better."""

    def __init__(self, costs: np.ndarray, rows: np.ndarray) -> None:
        self._costs = costs
        # Each coefficient is one number above 0 less another.
        self._both = np.concatenate([costs + 1e-3, -costs + 1e-3])
        self._rows = np.hstack([-rows[:, :-1], rows[:, :-1]])
        self._least = -rows[:, -1]

    def solve(
        self, low: np.ndarray | None = None, high: np.ndarray | None = None
    ) -> np.ndarray | None:
        count = len(self._costs)
        low = np.full(count, -MOST) if low is None else low
        high = np.full(count, MOST) if high is None else high
        above = np.column_stack([np.maximum(low, 0), np.maximum(high, 0)])
        below = np.column_stack([np.maximum(-high, 0), np.maximum(-low, 0)])
        bounds = np.vstack([above, below])
        found = linprog(self._both, self._rows, self._least, bounds=bounds, method="highs")
        return found.x[:count] - found.x[count:] if found.success else None

    def dive(self, x: np.ndarray, part: int) -> tuple[list[int], float] | None:
        """Makes one coefficient after another a multiple of ``1 / part``, each time the one that is
        closest to it, and tells what they cost then."""
        low, high = np.full(len(x), -float(MOST)), np.full(len(x), float(MOST))
        # Those that could not be made round yet: they may be once others are.
        later = np.zeros(len(x), dtype=bool)
        while True:
            off = np.abs(x * part - np.round(x * part))
            done = off < 1e-6
            low[done] = high[done] = np.round(x[done] * part) / part
            if done.all():
                return [round(it * part) for it in x], float(self._costs @ x)
            if (done | later).all():
                return None
            at = int(np.argmin(np.where(done | later, np.inf, off)))
            following = self._fix(x, at, part, low, high)
            if following is None:
                later[at] = True
            else:
                x = following
                later[:] = False

    def _fix(
        self, x: np.ndarray, at: int, part: int, low: np.ndarray, high: np.ndarray
    ) -> np.ndarray | None:
        near = round(x[at] * part)
        for whole in (near, near + (1 if x[at] * part > near else -1)):
            low[at] = high[at] = whole / part
            if (found := self.solve(low, high)) is not None:
                return found
        low[at], high[at] = -MOST, MOST
        return None
