"""Functions with parameters for types, and what those stand for where one is called.

What a parameter does is not known in the function by itself. Where it is called with a closure or a type
that is known, an instance of it is looked at in its place, as the compiler makes one.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, replace

from function import Function
from kinds import Type

Stands = dict[str, Type]

# How the type of a closure says what the parameters of the function around it stand for.
STANDS = "="


@dataclass(frozen=True)
class Recipe:
    """How an instance is made: of which function, and with what in place of its parameters."""

    of: str
    stands: tuple[tuple[str, Type], ...]

    def __str__(self) -> str:
        given = ", ".join(f"{name} = {type_}" for name, type_ in self.stands)
        return f"{self.of}::<{given}>"


def is_param(type_: Type) -> bool:
    plain = re.fullmatch(r"[A-Z][A-Z0-9]?", type_.name) and not type_.args
    return type_.name.startswith("impl ") or bool(plain)


def is_pointer(type_: Type) -> bool:
    """Whether it is any function that is given and returns this."""
    return type_.name.startswith("fn ") and "{" not in type_.name


def put(type_: Type, stands: Stands) -> Type:
    """The type with what parameters stand for. Closures remember that."""
    if not stands:
        return type_
    if type_.name in stands and not type_.args:
        return stands[type_.name]
    if type_.is_closure:
        args = type_.args or tuple(Type(STANDS, (Type(name), it)) for name, it in stands.items())
        return Type(type_.name, args)
    return Type(type_.name, tuple(put(it, stands) for it in type_.args))


def held(type_: Type) -> Stands:
    """What the type of a closure says of the parameters around it."""
    return {it.args[0].name: it.args[1] for it in type_.args if it.name == STANDS}


def instance(function: Function, recipe: Recipe) -> Function:
    stands = function.stands | dict(recipe.stands)
    types = {local: put(it, stands) for local, it in function.types.items()}
    return replace(function, name=str(recipe), types=types, stands=stands)
