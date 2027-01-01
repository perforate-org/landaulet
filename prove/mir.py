"""Reads the MIR that ``rustc --emit=mir`` prints: functions as blocks of plain statements.

MIR is what the compiler makes of Rust before it optimizes: every type is known, and ``for``, ``+=``
and methods are spelled out. What is not understood here is found out later, when it is run.
"""

from __future__ import annotations

import re
from collections.abc import Callable, Iterable, Mapping

from flow import heads, live_at, telling
from function import Function
from kinds import ANY_ITERATOR, Type, parted, split
from names import Names
from places import Part, Place, places

FUNCTION = re.compile(r"^fn ([^\n]+?)\(((?:_1: |\))[^\n]*) \{\n(.*?)^\}", re.MULTILINE | re.DOTALL)
BLOCK = re.compile(r"^    (bb\d+)(?: \(cleanup\))?: \{\n(.*?)^    \}", re.MULTILINE | re.DOTALL)
CONSTANT = re.compile(r"^(?:const|static) (\S+): .*? = const (.*);$", re.MULTILINE)


def read(text: str, names: Names, items: Callable[[str], str | None]) -> dict[str, Function]:
    """The functions in it. ``items`` tells what goes into one that makes something of an iterator."""
    return {it[1]: _function(it, names.read, items(it[1])) for it in FUNCTION.finditer(text)}


def constants(text: str) -> dict[str, str]:
    """What is written for each constant that is given by a plain value."""
    return dict(CONSTANT.findall(text))


def other_constants(text: str, names: Names) -> dict[str, Type]:
    """The types of those that some code makes."""
    found = re.findall(r"^(?:const|static) (.+) = \{$", text, re.MULTILINE)
    return {name: names.read(type_) for name, type_ in (split(it, ": ")[:2] for it in found)}


def _function(found: re.Match[str], read_type: Callable[[str], Type], item: str | None) -> Function:
    name, head, body = found.groups()
    args, returns = parted(f"({head}")
    given = dict(it.split(": ", 1) for it in split(args))
    declared = re.findall(r"^ *let (?:mut )?(_\d+): (.*);$", body, re.MULTILINE)
    texts = {"_0": returns.removeprefix(" -> "), **given, **dict(declared)}
    types = {local: read_type(it) for local, it in texts.items()}
    for param, each in _iterated(body, read_type, item).items():
        types = {local: _put(it, param, each) for local, it in types.items()}
    blocks = {
        block: [it.strip().rstrip(";") for it in code.strip("\n").split("\n")]
        for block, code in BLOCK.findall(body)
    }
    function = Function(name, list(given), types, blocks, _names(body, read_type))
    read_ = (it for line in function.statements() for it in places(line, read_type))
    function.fields = [it for place in read_ for it in _fields(types, place)]
    function.heads = heads(function)
    function.live = live_at(function)
    function.telling = telling(function)
    return function


def _iterated(body: str, read_type: Callable[[str], Type], item: str | None) -> dict[str, Type]:
    """The parameters of a function that are iterators, or make one, each as what it gives."""
    found = {}
    for param in set(re.findall(r" = <(\w+) as (?:IntoIterator|Iterator)>::", body)):
        next_ = rf"(_\d+) = <(?:{param}|<{param} as IntoIterator>::IntoIter) as Iterator>::next\("
        if (taken := re.search(next_, body)) and (
            option := re.search(
                rf"let (?:mut )?{taken[1]}: std::option::Option<(.*)>;$", body, re.MULTILINE
            )
        ):
            found[param] = Type(ANY_ITERATOR, (read_type(option[1]),))
        elif item:
            found[param] = Type(ANY_ITERATOR, (read_type(item),))
    return found


def _put(type_: Type, param: str, found: Type) -> Type:
    """The type with what a parameter stands for in its place."""
    is_it = type_.name == param and not type_.args
    if (
        is_it
        or type_.name.startswith(f"<{param} <{param} as ")
        and type_.name.endswith("::IntoIter")
    ):
        return found
    return Type(type_.name, tuple(_put(it, param, found) for it in type_.args))


def _names(body: str, read_type: Callable[[str], Type]) -> dict[str, str]:
    names: dict[str, str] = {}
    for called, local in re.findall(r"debug (\w+) => (.*);", body):
        if re.fullmatch(r"_\d+", local):
            names.setdefault(local, called)
        elif found := places(local, read_type):
            parts = [it.at[1] for it in found[0].steps if isinstance(it, Part)]
            if len(parts) == 1:
                names.setdefault(f"{found[0].local}.{parts[0]}", called)
    return names


def _fields(types: Mapping[str, Type], place: Place) -> Iterable[tuple[Type, Part]]:
    """What each field in a place is a field of."""
    type_ = types.get(place.local)
    for step in place.steps:
        if type_ is None:
            return
        if isinstance(step, Part):
            yield type_, step
            type_ = step.type
        else:
            type_ = type_.args[0] if type_.args else None
