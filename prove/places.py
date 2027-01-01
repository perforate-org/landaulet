"""Reads how MIR names places, as ``((*_1).0: usize)``."""

from __future__ import annotations

import functools
import re
from collections.abc import Callable
from dataclasses import dataclass

from kinds import Field, Type


class Unreadable(Exception):
    """No place that is understood."""


@dataclass(frozen=True)
class Deref:
    """What is behind a reference or a box."""


@dataclass(frozen=True)
class Part:
    """A field, with its type."""

    at: Field
    type: Type


@dataclass(frozen=True)
class Of:
    """An element of a slice, by the local that has its place."""

    local: str


@dataclass(frozen=True)
class Nth:
    """An element of a slice, from its start or, with a negative number, from its end."""

    at: int


@dataclass(frozen=True)
class Between:
    """A part of a slice, without so many elements at its start and its end."""

    start: int
    end: int


Step = Deref | Part | Of | Nth | Between


@dataclass(frozen=True)
class Place:
    local: str
    steps: tuple[Step, ...] = ()

    def then(self, step: Step) -> Place:
        return Place(self.local, (*self.steps, step))


class Reader:
    """Reads one place from the start of a text, and tells where it ends."""

    def __init__(self, text: str, types: Callable[[str], Type]) -> None:
        self._text, self._types, self.at = text, types, 0

    def _take(self, pattern: str) -> re.Match[str] | None:
        found = re.compile(pattern).match(self._text, self.at)
        if found:
            self.at = found.end()
        return found

    def place(self) -> Place:
        place, variant = self._one()
        if variant:
            raise Unreadable(self._text)
        return place

    def _one(self) -> tuple[Place, str]:
        if local := self._take(r"_\d+"):
            return self._elements(Place(local[0])), ""
        if not self._take(r"\("):
            raise Unreadable(self._text)
        if self._take(r"\*"):
            place = self.place().then(Deref())
            self._close()
            return self._elements(place), ""
        place, variant = self._one()
        if found := self._take(r" as (?:variant#)?(\w+)"):
            self._close()
            return place, found[1]
        place = place.then(self._field(variant))
        return self._elements(place), ""

    def _field(self, variant: str) -> Part:
        found = self._take(r"\.(\d+): ")
        if not found:
            raise Unreadable(self._text)
        start, depth = self.at, 0
        for at in range(start, len(self._text)):
            sign = self._text[at]
            if sign == ")" and not depth:
                self.at = at + 1
                return Part((variant, int(found[1])), self._types(self._text[start:at]))
            depth += (sign in "([{") - (sign in ")]}")
        raise Unreadable(self._text)

    def _close(self) -> None:
        if not self._take(r"\)"):
            raise Unreadable(self._text)

    def _elements(self, place: Place) -> Place:
        while found := self._take(r"\[(?:(_\d+)|(-?\d+) of \d+|(\d+):(-?\d*))\]"):
            local, nth, start, end = found.groups()
            if local:
                place = place.then(Of(local))
            elif nth:
                place = place.then(Nth(int(nth)))
            elif end and not end.startswith("-"):
                raise Unreadable(self._text)
            else:
                place = place.then(Between(int(start), -int(end or 0)))
        return place


def places(line: str, types: Callable[[str], Type]) -> list[Place]:
    """Every place in a statement that is more than a local."""
    found, at = [], 0
    while start := re.compile(r"\((?=[(*]*_\d)").search(line, at):
        reader = Reader(line[start.start() :], types)
        try:
            found.append(reader.place())
            at = start.start() + max(reader.at, 1)
        except (Unreadable, IndexError):
            at = start.start() + 1
    return found


def whole(types: Callable[[str], Type]) -> Callable[[str], Place]:
    """What reads a text that is one place and nothing else."""

    @functools.cache
    def read(text: str) -> Place:
        reader = Reader(text, types)
        place = reader.place()
        if reader.at != len(text):
            raise Unreadable(text)
        return place

    return read
