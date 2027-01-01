"""Runs functions on small inputs, to learn what a bound could be. Nothing is proved by that."""

from __future__ import annotations

import math
import random
import time
from dataclasses import dataclass, field, replace
from typing import Any

from actual import Actual
from frames import Frame, sizes
from function import START, Function
from kinds import Type
from library.ordering import LOGARITHMIC
from memory import Memory
from program import Program
from structure import UNSIGNED, behind, length
from terms import total
from values import Coll, Ref
from walk import Dead, Way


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
    calls: list[tuple[str, dict[str, int]]]
    to: str | None
    after: dict[str, int] | None


@dataclass
class Trace:
    """What a function did on one input."""

    sizes: dict[str, int]
    steps: int = 0
    pieces: list[Step] = field(default_factory=list)
    # What it was given, by the names of the arguments, and what it came to, or ``None`` if that took
    # too long to find out.
    given: dict[str, Any] = field(default_factory=dict)
    returned: Any = None
    # Whether it never ends with that.
    is_endless: bool = False


# How many pieces of a run are kept.
MOST_PIECES = 300

# How many of the last steps are looked at for a state that comes again.
WATCHED = 300


class Runner:
    """Runs one function, and what it calls, for so many steps at most."""

    def __init__(
        self, program: Program, name: str, limit: int, chance: random.Random, until: float
    ) -> None:
        self._program, self._name, self._limit, self._until = program, name, limit, until
        self.world = Actual(chance, self._inner)
        self.steps = 0
        self.pieces: list[Step] = []

    def call(self, function: Function, memory: Memory) -> Memory:
        """Runs it to its end. What it returns is in the memory it ends with."""
        self._count(1)
        at, seen = START, set()
        while True:
            way = self._piece(function, at, memory)
            if way.returns:
                return way.memory
            if way.to is None:
                raise Stopped
            at, memory = way.to, way.memory
            if self.steps > self._limit - WATCHED:
                now = f"{at} {memory.values}"
                if now in seen:
                    raise Endless
                seen.add(now)

    def _piece(self, function: Function, at: str, memory: Memory) -> Way:
        before = sizes_at(function, at, memory)
        way = Way(function, self.world, memory)
        way.go(at)
        proved = self._program.proved
        given = [(proved[name], sizes) for name, sizes in way.calls if name in LOGARITHMIC]
        self._count(way.steps + sum(math.ceil(total(it.bound, by, None)) for it, by in given))
        if function.name == self._name:
            after = sizes_at(function, way.to, way.memory) if way.to else None
            self.pieces.append(Step(at, before, way.steps, way.calls, way.to, after))
        return way

    def _inner(self, way: Way, function: Function, frame: Frame) -> Any:
        ended = self.call(function, frame.memory)
        for cell, ref in frame.lent.items():
            if not self._program.writes(frame.memory.types[cell]):
                way.memory.write(ref, ended.values[cell])
        return ended.values.get("_0", ())

    def _count(self, steps: int) -> None:
        self.steps += steps
        if self.steps > self._limit or time.monotonic() > self._until:
            raise Long


class Stopped(Exception):
    """The program panicked."""


def _input(memory: Memory, type_: Type, label: str, chance: random.Random, largest: int) -> Any:
    """Something of this type. More is not known of what a function is given."""
    plain = behind(type_)
    if plain.name == "&mut" and behind(plain.args[0]).name in ("[]", "Vec"):
        cell = f"*{label}"
        memory.types[cell] = plain.args[0]
        memory.values[cell] = _input(memory, plain.args[0], label, chance, largest)
        return Ref(cell)
    if plain.name in ("[]", "Vec") and length(plain) is None:
        element = plain.args[0]
        if element.name in UNSIGNED or element.name == "bool":
            return _list(element, chance, largest)
        return replace(memory.any(type_, label), len=chance.randrange(largest))
    if plain.name in UNSIGNED:
        return chance.randrange(chance.choice([4, 13, 13, 200]) if largest > 9 else 13)
    return chance.random() < 0.5 if plain.name == "bool" else memory.any(type_, label)


def _list(element: Type, chance: random.Random, largest: int) -> Coll:
    top = chance.choice([2, 5, 50])
    items: list[Any] = [chance.randrange(top) for _ in range(chance.randrange(largest))]
    order = chance.randrange(3)
    if order:
        items.sort(reverse=order == 2)
    if element.name == "bool":
        items = [it % 2 == 1 for it in items]
    return Coll(len(items), {}, items)


def sizes_at(function: Function, at: str, memory: Memory) -> dict[str, int]:
    """The sizes that a bound may speak of there."""
    if at == START:
        return sizes(memory)
    return sizes(memory, [it for it in function.needed(at) if it in function.telling])


def run(program: Program, name: str, inputs: Inputs, chance: random.Random, until: float) -> Trace:
    """What the function does with something."""
    function = program.functions[name]
    runner = Runner(program, name, inputs.limit, chance, until)
    memory = Memory(program, runner.world, dict(function.types), stands=function.stands)
    for local in function.args:
        type_ = function.types[local]
        memory.values[local] = _input(memory, type_, local, chance, inputs.largest)
    trace = Trace(sizes(memory), given=_shown(memory, function))
    # Only a run on what is known shows that there is no end to it.
    runner.world.is_guess = False
    try:
        trace.returned = runner.call(function, memory).values.get("_0", ())
    except Stopped:
        trace.returned = "panic"
    except (Long, RecursionError, Dead):
        pass
    except Endless:
        trace.is_endless = not runner.world.is_guess
    trace.steps, trace.pieces = runner.steps, runner.pieces
    return trace


def _shown(memory: Memory, function: Function) -> dict[str, Any]:
    """What it is given, by the names of the arguments, where that is a number or a list of them."""
    shown = {}
    for local in function.args:
        value = memory.values[local]
        value = memory.read(value) if isinstance(value, Ref) else value
        items = value.items if isinstance(value, Coll) else value
        shown[function.called(local)] = list(items) if isinstance(items, list) else items
    return shown


@dataclass
class Inputs:
    """What inputs to run a function on, the same ones each time."""

    count: int
    # Slices are shorter than this.
    largest: int
    # How many steps a run may take, and how many of its pieces are kept.
    limit: int
    kept: int = MOST_PIECES
    # How long all of them may take.
    seconds: float = 3


def sample(program: Program, name: str, inputs: Inputs) -> list[Trace]:
    """What it does with some inputs."""
    chance = random.Random(inputs.largest)
    traces = []
    until = time.monotonic() + inputs.seconds
    for _ in range(inputs.count):
        if time.monotonic() > until:
            break
        trace = run(program, name, inputs, chance, until)
        trace.pieces = chance.sample(trace.pieces, min(len(trace.pieces), inputs.kept))
        traces.append(trace)
    return traces
