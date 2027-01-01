"""Numbers, characters and truths."""

from __future__ import annotations

from typing import Any

from arithmetic import is_number
from library.asked import NONE, Asked, known
from library.closures import invoke
from structure import BITS, UNSIGNED
from values import Coll, Unsupported
from world import span

# What takes a time that no number changes, and returns a number, or several, that may be any.
ANY = {
    "pow",
    "abs_diff",
    "count_ones",
    "leading_zeros",
    "trailing_zeros",
    "is_power_of_two",
    "ilog2",
}
ANY |= {
    "isqrt",
    "div_ceil",
    "next_power_of_two",
    "checked_pow",
    "saturating_pow",
    "wrapping_pow",
    "abs",
}
ANY |= {"rotate_left", "rotate_right", "swap_bytes", "signum", "rem_euclid", "div_euclid", "ilog10"}
ANY |= {"unsigned_abs", "is_negative", "is_positive", "count_zeros", "checked_div", "checked_rem"}
ANY |= {"wrapping_neg", "wrapping_shl", "wrapping_shr", "overflowing_add", "overflowing_sub"}
ANY |= {"overflowing_mul", "checked_neg", "midpoint", "checked_next_power_of_two", "to_le_bytes"}


def _wrapping(asked: Asked) -> Any:
    a, b = asked.args
    sign = asked.call.name.rpartition("_")[2].title()
    if isinstance(a, int) and isinstance(b, int):
        return asked.way.making.arithmetic.compute(sign, a, b, asked.of)
    # Such numbers are seldom sizes, and to tell where they wrap makes many ways of one.
    return asked.any()


def _saturating(asked: Asked) -> Any:
    a, b = asked.args
    if asked.of.name not in UNSIGNED:
        return asked.any()
    most = span(asked.of.name)[1]
    if asked.call.name == "saturating_sub":
        return a - b if asked.choose(a >= b) else 0
    if asked.call.name == "saturating_add":
        return a + b if asked.choose(a + b <= most) else most
    return a * b if asked.choose(a * b <= most) else most


def _checked(asked: Asked) -> Any:
    a, b = asked.args
    if asked.of.name not in UNSIGNED:
        return asked.any()
    made = {"checked_add": a + b, "checked_sub": a - b, "checked_mul": a * b}[asked.call.name]
    fits = asked.choose(made >= 0) and asked.choose(made <= span(asked.of.name)[1])
    return asked.some(made) if fits else NONE


@known(*(f"{it}::*" for it in BITS))
def _number(asked: Asked) -> Any:
    name = asked.call.name
    if name in ("wrapping_add", "wrapping_sub", "wrapping_mul"):
        return _wrapping(asked)
    if name in ("saturating_add", "saturating_sub", "saturating_mul"):
        return _saturating(asked)
    if name in ("checked_add", "checked_sub", "checked_mul"):
        return _checked(asked)
    if name in ANY or name.startswith(("is_ascii", "to_ascii", "eq_ignore_ascii")):
        return asked.any()
    if name in ("from_str_radix",) and isinstance(asked.held(0), Coll):
        asked.way.spend(asked.held(0).len)
        return asked.any()
    raise Unsupported(f"a call of `{asked.of}::{name}`")


@known("f64::*", "f32::*", "char::*", "Duration::*")
def _any(asked: Asked) -> Any:
    """All that these types have by themselves takes a time that depends on nothing."""
    return asked.any()


@known("hint::black_box", "hint::must_use", "must_use", "identity")
def _same(asked: Asked) -> Any:
    return asked.args[0]


def _operator(sign: str, *traits: str) -> None:
    @known(*traits)
    def do(asked: Asked) -> Any:
        """One between numbers, of which one is borrowed."""
        a, b = asked.held(0), asked.held(1)
        if asked.type(0).name not in (*BITS, "f64", "f32"):
            raise Unsupported(f"a call of `{asked.call}`")
        if sign in ("Div", "Rem") and is_number(b):
            asked.way.need(b != 0)
        return asked.way.making.arithmetic.compute(sign, a, b, asked.to)


def _assigning(sign: str, *traits: str) -> None:
    @known(*traits)
    def do(asked: Asked) -> Any:
        of = asked.type(0)
        if of.name not in (*BITS, "f64", "f32"):
            raise Unsupported(f"a call of `{asked.call}`")
        made = asked.way.making.arithmetic.compute(sign, asked.held(0), asked.held(1), of)
        asked.put(made)
        return ()


for _sign in ("Add", "Sub", "Mul", "Div", "Rem"):
    _operator(_sign, f"{_sign}::{_sign.lower()}")
    _assigning(_sign, f"{_sign}Assign::{_sign.lower()}_assign")


@known("Neg::neg")
def _negative(asked: Asked) -> Any:
    if asked.type(0).name not in (*BITS, "f64", "f32"):
        raise Unsupported(f"a call of `{asked.call}`")
    return asked.any()


@known("Not::not")
def _not(asked: Asked) -> Any:
    return asked.way.making.arithmetic.turned(asked.held(0), asked.to)


@known("bool::then")
def _then(asked: Asked) -> Any:
    if not asked.choose(asked.args[0]):
        return NONE
    return asked.some(invoke(asked, 1, [], asked.to.args[0]))


@known("bool::then_some")
def _then_some(asked: Asked) -> Any:
    return asked.some(asked.args[1]) if asked.choose(asked.args[0]) else NONE


def smaller(asked: Asked, a: Any, b: Any) -> Any:
    return a if asked.choose(a <= b) else b


def are_numbers(asked: Asked) -> bool:
    return is_number(asked.held(0)) and is_number(asked.held(1))
