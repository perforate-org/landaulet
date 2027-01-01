"""What a call names."""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass, replace

from kinds import Type, split


@dataclass(frozen=True)
class Call:
    """What a call names: ``<of as trait>::name``, ``of::name`` or a path."""

    name: str
    of: Type | None = None
    trait: str | None = None
    path: str = ""
    # What stands in `::<>` after it.
    given: tuple[Type, ...] = ()

    def __str__(self) -> str:
        return f"{self.of}::{self.name}" if self.of else self.path


def read_call(text: str, read: Callable[[str], Type]) -> Call:
    """A path as MIR writes it, as `<Vec<T> as Deref>::deref` or `Vec::<T>::push`."""
    parts = split(text, "::")
    given: tuple[Type, ...] = ()
    if len(parts) > 1 and parts[-1].startswith("<") and not parts[-1].startswith("<impl"):
        given = tuple(read(it) for it in split(parts[-1][1:-1]) if not it.startswith("'"))
        parts = parts[:-1]
    *before, name = parts
    call = _in_type(name, before, read) if before else None
    return replace(call or Call(name, path="::".join(parts)), given=given)


def _in_type(name: str, before: list[str], read: Callable[[str], Type]) -> Call | None:
    """A call of something of a type, by what stands before its name."""
    last = before[-1]
    if last.startswith("<impl at"):
        return None
    if last.startswith("<impl ") and len(split(last[1:-1], " as ")) == 1:
        return Call(name, of=read(last[6:-1]))
    if last.startswith("<") and len(before) == 1:
        *of, trait = split(last[1:-1], " as ")
        trait = re.sub(r"<.*", "", trait, flags=re.DOTALL).split("::")[-1]
        return Call(name, read(" as ".join(of)), trait)
    of_ = before[:-1] if last.startswith("<") else before
    is_type = re.match(r"[A-Z]", of_[-1]) or last.startswith("<")
    return Call(name, of=read("::".join(before))) if is_type else None
