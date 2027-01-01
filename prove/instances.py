"""Which instance of a function with parameters is meant, by what it is called with."""

from __future__ import annotations

import itertools
from collections.abc import Sequence
from dataclasses import dataclass, field
from typing import Any

from function import Function
from generics import Stands, is_param, is_pointer
from iterators import each_of
from kinds import ANY_ITERATOR, Type
from program import Program
from values import Code

REFERENCES = {"&", "&mut", "Box"}


class Conflict(Exception):
    """One parameter would have to stand for two things."""


def meant(
    program: Program, function: Function, values: Sequence[Any], types: Sequence[Type]
) -> Function:
    """The function, or an instance of it if it has parameters that it is known what they are."""
    called = [
        value.type if isinstance(value, Code) else type_
        for value, type_ in itertools.zip_longest(values, types)
    ]
    finding = Finding(program)
    try:
        for own, given in zip([*function.given, function.returns], called, strict=False):
            if given is not None:
                finding.unify(own, given)
    except Conflict:
        return function
    stands = {name: it for name, it in finding.found.items() if it.name != name}
    # A pointer that it makes itself is not the one that it is given.
    makes = any("FnPointer" in line for line in function.statements())
    if not stands or makes and any(is_pointer(Type(name)) for name in stands):
        return function
    return program.instance(function, stands)


@dataclass
class Finding:
    """Finds what parameters stand for, from types as a function has them and as it is called."""

    program: Program
    found: Stands = field(default_factory=dict)

    def unify(self, own: Type, given: Type) -> None:
        if is_pointer(own):
            self._point(own, given)
        elif own == given:
            # Every pointer of this type that the function can see has to be the same one.
            for it in filter(is_pointer, own.within()):
                self._point(it, it)
        elif is_param(given.behind):
            return
        elif is_param(own):
            self.found.setdefault(own.name, given)
        else:
            self._unify_parts(own, given)

    def _point(self, own: Type, given: Type) -> None:
        if self.program.wanders(own) or self.found.setdefault(own.name, given) != given:
            raise Conflict

    def _unify_parts(self, own: Type, given: Type) -> None:
        if own.name == ANY_ITERATOR:
            item = each_of(self.program, given)
            pairs = [(own.args[0], item)] if item else []
        elif own.name == given.name:
            pairs = list(zip(own.args, given.args, strict=False))
        elif own.name in REFERENCES:
            pairs = [(own.args[0], given)]
        else:
            pairs = [(own, given.args[0])] if given.name in REFERENCES else []
        for one, other in pairs:
            self.unify(one, other)
