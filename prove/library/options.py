"""``Option``, ``Result``, and what ``?`` becomes."""

from __future__ import annotations

from typing import Any

from calls import Call
from kinds import Type
from library.asked import NONE, Asked, known
from library.closures import invoke
from library.costs import drop
from places import Part
from structure import behind
from values import Made, Ref, Unsupported

# The variant that holds what is wanted, and the other.
SIDES = {"Option": ("Some", "None"), "Result": ("Ok", "Err")}


def holds(asked: Asked, at: int = 0) -> bool:
    """Whether it is ``Some`` or ``Ok``."""
    value, type_ = asked.held(at), asked.type(at)
    good, _ = SIDES[type_.name]
    if not isinstance(value, Made):
        raise Unsupported(f"a `{type_}` of which nothing is known")
    if value.variant is not None:
        return value.variant == good
    if not value.label:
        return asked.choose(asked.memory.new(Type("bool")))
    variants = asked.memory.program.variants(type_)
    number = asked.memory.world.number(f"{value.label}.#", 0, 1)
    return asked.choose(number == variants.index(good))


def inner(asked: Asked, at: int = 0, *, good: bool = True) -> tuple[Any, Type]:
    """What is in it, and its type."""
    type_ = asked.type(at)
    side = SIDES[type_.name][0 if good else 1]
    part = Part((side, 0), asked.memory.program.fields(type_)[side, 0])
    if isinstance(asked.args[at], Ref) and asked.types[at].name == "&mut":
        ref = asked.args[at].then(part)
        value = asked.memory.read(ref)
        return (value if isinstance(value, Ref) else ref), Type("&mut", (part.type,))
    return asked.memory.part(asked.held(at), type_, part), part.type


def made(variant: str, *value: Any) -> Made:
    return Made("", {(variant, at): it for at, it in enumerate(value)}, variant)


def _both(*names: str) -> list[str]:
    return [f"{of}::{it}" for of in SIDES for it in names]


@known(*_both("is_some", "is_ok"))
def _is_good(asked: Asked) -> bool:
    return holds(asked)


@known(*_both("is_none", "is_err"))
def _is_bad(asked: Asked) -> bool:
    return not holds(asked)


@known(*_both("unwrap", "expect"))
def _unwrapped(asked: Asked) -> Any:
    asked.way.need(holds(asked))
    return inner(asked)[0]


@known("Result::unwrap_err", "Result::expect_err")
def _unwrapped_error(asked: Asked) -> Any:
    asked.way.need(not holds(asked))
    return inner(asked, good=False)[0]


@known(*_both("unwrap_or"))
def _or_other(asked: Asked) -> Any:
    return inner(asked)[0] if holds(asked) else asked.args[1]


@known(*_both("unwrap_or_default"))
def _or_default(asked: Asked) -> Any:
    if holds(asked):
        return inner(asked)[0]
    return asked.way.called(Call("default", asked.to, "Default"), [], asked.to)


@known(*_both("unwrap_or_else"))
def _or_made(asked: Asked) -> Any:
    if holds(asked):
        return inner(asked)[0]
    return invoke(asked, 1, _error(asked), asked.to)


def _error(asked: Asked) -> list[tuple[Any, Type]]:
    return [inner(asked, good=False)] if asked.type().name == "Result" else []


@known(*_both("map", "and_then", "map_err"))
def _mapped(asked: Asked) -> Any:
    name, good = asked.call.name, holds(asked)
    kept = name == "map_err"
    if good == kept:
        return _carried(asked, good=good)
    to = behind(asked.to)
    side = SIDES[to.name][0 if good else 1]
    if name == "and_then":
        return invoke(asked, 1, [inner(asked)], asked.to)
    of = asked.memory.program.fields(to)[side, 0]
    return made(side, invoke(asked, 1, [inner(asked, good=good)], of))


def _carried(asked: Asked, *, good: bool) -> Made:
    """The same variant with the same in it, in another type."""
    side = SIDES[asked.type().name][0 if good else 1]
    return NONE if side == "None" else made(side, inner(asked, good=good)[0])


@known(*_both("map_or", "map_or_else"))
def _mapped_or(asked: Asked) -> Any:
    if holds(asked):
        return invoke(asked, 2, [inner(asked)], asked.to)
    if asked.call.name == "map_or":
        return asked.args[1]
    return invoke(asked, 1, _error(asked), asked.to)


@known(*_both("is_some_and", "is_ok_and", "is_none_or"))
def _and_so(asked: Asked) -> Any:
    if holds(asked):
        return invoke(asked, 1, [inner(asked)], asked.to)
    return asked.call.name == "is_none_or"


@known("Option::filter")
def _filtered(asked: Asked) -> Any:
    if not holds(asked):
        return NONE
    value, of = inner(asked)
    if asked.choose(invoke(asked, 1, [(value, Type("&", (of,)))], Type("bool"))):
        return asked.some(value)
    drop(asked.way, of, value)
    return NONE


@known("Option::ok_or", "Option::ok_or_else")
def _or_error(asked: Asked) -> Any:
    if holds(asked):
        return made("Ok", inner(asked)[0])
    if asked.call.name == "ok_or":
        return made("Err", asked.args[1])
    return made("Err", invoke(asked, 1, [], behind(asked.to).args[1]))


@known("Result::ok", "Result::err")
def _only(asked: Asked) -> Any:
    wanted = asked.call.name == "ok"
    if holds(asked) != wanted:
        value, of = inner(asked, good=not wanted)
        drop(asked.way, of, value)
        return NONE
    return asked.some(inner(asked, good=wanted)[0])


@known(*_both("as_ref", "as_mut", "as_deref", "as_deref_mut"))
def _lent(asked: Asked) -> Any:
    if asked.types[0].name != "&mut":
        return asked.held()
    good = holds(asked)
    return _carried(asked, good=good)


@known(*_both("or", "or_else"))
def _or(asked: Asked) -> Any:
    if holds(asked):
        return _carried(asked, good=True)
    if asked.call.name == "or":
        return asked.args[1]
    return invoke(asked, 1, _error(asked), asked.to)


@known(*_both("and"))
def _and(asked: Asked) -> Any:
    return asked.args[1] if holds(asked) else _carried(asked, good=False)


@known("Option::zip")
def _zipped(asked: Asked) -> Any:
    if holds(asked) and holds(asked, 1):
        pair = {("", 0): inner(asked)[0], ("", 1): inner(asked, 1)[0]}
        return asked.some(Made("", pair))
    return NONE


@known("Option::flatten")
def _flattened(asked: Asked) -> Any:
    return inner(asked)[0] if holds(asked) else NONE


@known("Option::transpose")
def _transposed(asked: Asked) -> Any:
    return asked.within({}) if holds(asked) else made("Ok", NONE)


@known("Option::insert", "Option::get_or_insert", "Option::get_or_insert_with")
def _inserted(asked: Asked) -> Any:
    ref = asked.args[0]
    of = asked.memory.program.fields(asked.type())["Some", 0]
    if asked.call.name == "insert" or not holds(asked):
        late = asked.call.name.endswith("with")
        value = invoke(asked, 1, [], of) if late else asked.args[1]
        asked.put(asked.some(value))
    return ref.then(Part(("Some", 0), of))


@known("Try::branch")
def _branched(asked: Asked) -> Any:
    if holds(asked):
        return made("Continue", inner(asked)[0])
    return made("Break", _carried(asked, good=False))


@known("Try::from_output")
def _output(asked: Asked) -> Any:
    return made(SIDES[behind(asked.to).name][0], asked.args[0])


@known("FromResidual::from_residual")
def _residual(asked: Asked) -> Any:
    """What ``?`` returns: the error, turned into that of the function."""
    to = behind(asked.to)
    if to.name == "Option":
        return NONE
    value, of = inner(asked, good=False)
    wanted = to.args[1]
    if of == wanted:
        return made("Err", value)
    call = Call("from", wanted, "From")
    return made("Err", asked.way.called(call, [(value, of)], wanted))


@known("Option::Some", "Result::Ok", "Result::Err")
def _built(asked: Asked) -> Any:
    return made(asked.call.name, asked.args[0])
