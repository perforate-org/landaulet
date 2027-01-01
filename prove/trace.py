"""Runs functions on small inputs, to learn what a bound could be. Nothing is proved by that."""

from __future__ import annotations

import random
from dataclasses import dataclass, field
from typing import Any

from mir import BITS, START, Function
from values import Slice, Unsupported, all_sizes, element, sized, sizes_at
from walk import Numbers, Way


class Long(Exception):
    """A run takes too long to follow."""


class Endless(Exception):
    """A run came to a state that it was in before, and so never ends."""


@dataclass
class Step:
    """A piece that ran: the sizes at its start, what it cost, and the sizes where it went."""

    at: str
    sizes: dict[str, int]
    steps: int
    calls: list[tuple[str, list[Any]]]
    to: str | None
    after: dict[str, int] | None


@dataclass
class Trace:
    """What a function did on one input."""

    sizes: dict[str, int]
    steps: int = 0
    pieces: list[Step] = field(default_factory=list)
    endless: list[Any] | None = None


# How many pieces of a run are kept.
MOST_PIECES = 300

# How many of the last steps are looked at for a state that comes again.
WATCHED = 300


class Runner:
    """Runs one function, and what it calls, for so many steps at most."""

    def __init__(self, functions: dict[str, Function], name: str, limit: int) -> None:
        self._functions, self._name, self._limit = functions, name, limit
        self.steps = 0
        self.pieces: list[Step] = []

    def call(self, name: str, args: list[Any]) -> Any:
        function = self._functions[name]
        self._count(1)
        at, state = START, dict(zip(function.args, args))
        seen: set[str] = set()
        while True:
            way = self._piece(function, at, state)
            if way.returns:
                return way.state.get("_0", ())
            if way.to is None:
                raise Stopped
            at, state = way.to, {it: way.state[it] for it in function.needed(way.to)}
            if self.steps > self._limit - WATCHED:
                now = f"{at} {state}"
                if now in seen:
                    raise Endless
                seen.add(now)

    def _piece(self, function: Function, at: str, state: dict[str, Any]) -> Way:
        sizes = sizes_at(function, at, state)
        way = Way(function, self._functions, Numbers(self._inner), dict(state))
        way.go(at)
        self._count(way.steps)
        if function.name == self._name:
            after = sizes_at(function, way.to, way.state) if way.to else None
            given = [(it, all_sizes(self._functions[it].args, args)) for it, args in way.calls]
            self.pieces.append(Step(at, sizes, way.steps, given, way.to, after))
        return way

    def _inner(self, name: str, args: list[Any]) -> Any:
        return self.call(name, args)

    def _count(self, steps: int) -> None:
        self.steps += steps
        if self.steps > self._limit:
            raise Long


class Stopped(Exception):
    """The program panicked."""


def _input(type_: str, chance: random.Random, largest: int) -> Any:
    """Something of this type. More is not known of what a function is given."""
    if type_ == "bool":
        return chance.random() < 0.5
    if type_ in BITS:
        return chance.randrange(chance.choice([4, 13, 13, 200]) if largest > 9 else 13)
    made, _ = sized(type_) or (None, ())
    if made is not Slice:
        raise Unsupported(f"an argument of the type `{type_}`")
    top = chance.choice([2, 5, 50])
    items: list[Any] = [chance.randrange(top) for _ in range(chance.randrange(largest))]
    order = chance.randrange(3)
    if order:
        items.sort(reverse=order == 2)
    if element(type_) == "bool":
        items = [it % 2 == 1 for it in items]
    return Slice(len(items), items)


def copied(args: list[Any]) -> list[Any]:
    return [Slice(it.len, list(it.items)) if isinstance(it, Slice) else it for it in args]


def run(functions: dict[str, Function], name: str, args: list[Any], limit: int) -> Trace:
    """What the function does with these. The arguments stay as they are."""
    function = functions[name]
    trace = Trace(all_sizes(function.args, args))
    runner = Runner(functions, name, limit)
    try:
        runner.call(name, copied(args))
    except (Stopped, Long, RecursionError):
        pass
    except Endless:
        trace.endless = args
    trace.steps, trace.pieces = runner.steps, runner.pieces
    return trace


@dataclass
class Inputs:
    """What inputs to run a function on, the same ones each time."""

    count: int
    # Slices are shorter than this.
    largest: int
    # How many steps a run may take, and how many of its pieces are kept.
    limit: int
    kept: int = MOST_PIECES


def sample(functions: dict[str, Function], name: str, inputs: Inputs) -> list[Trace]:
    """What it does with some inputs."""
    chance = random.Random(inputs.largest)
    function = functions[name]
    traces = []
    for _ in range(inputs.count):
        args = [_input(function.types[it], chance, inputs.largest) for it in function.args]
        trace = run(functions, name, args, inputs.limit)
        trace.pieces = chance.sample(trace.pieces, min(len(trace.pieces), inputs.kept))
        traces.append(trace)
    return traces
