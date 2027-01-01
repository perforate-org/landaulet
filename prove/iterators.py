"""What the types of the standard library's iterators say of them."""

from __future__ import annotations

from kinds import ANY_ITERATOR, Type, item_of
from program import Program
from structure import UNSIGNED, behind
from values import Pace

USIZE = Type("usize")

# What a range may count by.
COUNTED = set(UNSIGNED)

# Those that go over something held elsewhere, with what an item is, of what the type is of.
PLAIN = {
    ANY_ITERATOR: 0,
    "slice::Iter": 0,
    "slice::IterMut": 0,
    "vec::IntoIter": 0,
    "array::IntoIter": 0,
    "vec_deque::Iter": 0,
    "btree_set::Iter": 0,
    "btree_set::IntoIter": 0,
    "btree_map::Keys": 0,
    "btree_map::IntoKeys": 0,
    "btree_map::Values": 1,
    "btree_map::IntoValues": 1,
    "hash_set::Iter": 0,
    "hash_map::Keys": 0,
    "hash_map::Values": 1,
    "option::IntoIter": 0,
    "option::Iter": 0,
    "iter::Once": 0,
    "vec::Drain": 0,
}
PAIRS = {"btree_map::Iter", "btree_map::IntoIter", "hash_map::Iter", "hash_map::IntoIter"}
STR = Type("&", (Type("str"),))
OF_TEXTS = {
    "Chars": Type("char"),
    "Bytes": Type("u8"),
    "CharIndices": Type("()", (USIZE, Type("char"))),
}
OF_TEXTS |= dict.fromkeys(["Split", "RSplit", "SplitN", "RSplitN", "Lines", "SplitWhitespace"], STR)
OF_TEXTS |= dict.fromkeys(
    ["SplitTerminator", "SplitAsciiWhitespace", "SplitInclusive", "Matches"], STR
)

# Those that give what another gives: all of it, or some.
SAME = {"Rev", "Copied", "Cloned", "Fuse", "Peekable", "Chain", "StepBy", "Skip", "Take", "Inspect"}
SOME = {
    ANY_ITERATOR,
    "Skip",
    "StepBy",
    "Filter",
    "TakeWhile",
    "SkipWhile",
    "FilterMap",
    "Flatten",
    "FlatMap",
    "MapWhile",
}
# Those with a function in them.
WORKING = {"Map", "Filter", "FilterMap", "FlatMap", "TakeWhile", "SkipWhile", "Inspect", "MapWhile"}
WORKING |= {"Flatten", "Cloned", ANY_ITERATOR, *OF_TEXTS}


def item(program: Program, type_: Type) -> Type | None:
    """What an iterator of this type gives, or ``None`` if it is none that is known."""
    name, args = type_.name, type_.args
    if name in PLAIN:
        found = args[PLAIN[name]]
        return Type("&mut", (found,)) if name == "slice::IterMut" else found
    if name in PAIRS:
        return Type("()", args[:2])
    if name in OF_TEXTS:
        return OF_TEXTS[name]
    return _adapted(program, type_)


def _adapted(program: Program, type_: Type) -> Type | None:
    """What one gives that is put around another."""
    name, args = type_.name, type_.args
    if name in SAME | {"Filter", "TakeWhile", "SkipWhile"}:
        return item(program, args[0])
    if name in ("Map", "FilterMap", "MapWhile"):
        made = _made(program, args[1])
        return made if name == "Map" or made is None else made.args[0]
    if name == "FlatMap":
        return each_of(program, args[1])
    if name in ("Enumerate", "Zip", "Flatten"):
        return _of_items(program, name, [item(program, it) for it in args])
    return args[0] if name in ("ops::Range", "RangeInclusive") else None


def _of_items(program: Program, name: str, items: list[Type | None]) -> Type | None:
    """What is made of what the iterators in it give."""
    known = [it for it in items if it is not None]
    if len(known) < len(items):
        return None
    if name == "Flatten":
        return each_of(program, known[0])
    return Type("()", (USIZE, known[0]) if name == "Enumerate" else tuple(known))


def _made(program: Program, function: Type) -> Type | None:
    found = program.function_of(function)
    if found:
        return found.returns
    plain = item_of(function)
    return program.type(plain.returns) if plain else None


def each_of(program: Program, type_: Type) -> Type | None:
    """What ``into_iter`` of it gives."""
    plain = behind(type_)
    if plain.name in ("Option", "Result", "Vec", "[]", "VecDeque", "BTreeSet", "HashSet"):
        return plain.args[0]
    if plain.name in ("BTreeMap", "HashMap"):
        return Type("()", plain.args[:2])
    return item(program, plain)


def works(type_: Type) -> bool:
    return any(it.name in WORKING for it in type_.within())


def pace(type_: Type) -> Pace:
    return Pace.SOME if any(it.name in SOME for it in type_.within()) else Pace.EACH
