"""Texts."""

from __future__ import annotations

from typing import Any

from library.asked import NONE, Asked, known, names_of
from library.closures import work
from structure import behind
from values import Coll, Iter, Made, Number, Unsupported
from world import MOST

# What looks for something in a text, and returns no more than the text.
PARTS = "trim trim_start trim_end trim_matches trim_start_matches trim_end_matches strip_prefix"
PARTS += " strip_suffix split_once rsplit_once get"
ASKS = "contains starts_with ends_with find rfind is_char_boundary eq_ignore_ascii_case is_ascii"
CASES = "to_lowercase to_uppercase to_ascii_lowercase to_ascii_uppercase repeat replace replacen"
SPLITS = (
    "split rsplit splitn rsplitn split_terminator split_whitespace lines split_ascii_whitespace"
)
SPLITS += " split_inclusive matches"


def _looked(asked: Asked) -> Number:
    """What it takes to go over a text once, and over what is looked for."""
    len_ = asked.coll().len
    if len(asked.args) < 2:
        return len_
    wanted, type_ = asked.held(1), behind(asked.types[1])
    if isinstance(wanted, Coll):
        return len_ + wanted.len
    if type_.name.startswith("fn ") or type_.is_closure:
        return len_ * (1 + work(asked, 1, [{}])[0])
    return len_


@known(*names_of(PARTS, "str"))
def _part(asked: Asked) -> Any:
    asked.way.spend(_looked(asked))
    len_ = asked.coll().len
    names = ["len", "Some.0.len", "Some.0.0.len", "Some.0.1.len"]
    return asked.within(dict.fromkeys(names, len_))


@known("str::split_at")
def _halves(asked: Asked) -> Any:
    at, len_ = asked.args[1], asked.coll().len
    asked.way.need(at <= len_)
    return Made("", {("", 0): Coll(at), ("", 1): Coll(len_ - at)})


@known(*names_of(ASKS, "str"), "String::contains")
def _asked(asked: Asked) -> Any:
    asked.way.spend(_looked(asked))
    return asked.within({"Some.0": asked.coll().len})


@known("str::parse")
def _parsed(asked: Asked) -> Any:
    to = behind(asked.to).args[0]
    if asked.memory.program.is_own(to):
        raise Unsupported(f"a `{to}` read from a text")
    asked.way.spend(asked.coll().len)
    return asked.any()


@known(*names_of(CASES, "str"))
def _changed(asked: Asked) -> Any:
    len_ = asked.coll().len
    if asked.call.name == "replace":
        by = asked.coll(2).len
        asked.way.spend(_looked(asked) + (len_ + 1) * by)
        return asked.within({"len": len_ + (len_ + 1) * by})
    if asked.call.name in ("repeat", "replacen"):
        raise Unsupported(f"a call of `{asked.call}`")
    asked.way.spend(len_)
    return asked.within({"len": 3 * asked.coll().len})


@known(*names_of(SPLITS, "str"))
def _pieces(asked: Asked) -> Iter:
    taken, len_ = _looked(asked), asked.coll().len
    return Iter(len_ + 1, {"len": len_}, taken)


@known("str::chars", "str::bytes", "str::char_indices")
def _signs(asked: Asked) -> Iter:
    return Iter(asked.coll().len, {}, 0)


@known("String::push", "String::push_str", "String::insert", "String::insert_str")
def _added(asked: Asked) -> Any:
    coll, added = asked.coll(), asked.args[-1]
    more = added.len if isinstance(added, Coll) else 4
    asked.way.need(coll.len + more <= MOST)
    if isinstance(added, Coll):
        asked.way.spend(added.len)
    if asked.call.name.startswith("insert"):
        asked.way.spend(coll.len)
    is_sign = not isinstance(added, Coll)
    asked.put(Coll(asked.up_to(coll.len + more) if is_sign else coll.len + more))
    return ()


@known("Chars::as_str")
def _rest(asked: Asked) -> Any:
    made = asked.held()
    if not isinstance(made, Iter):
        raise Unsupported("the rest of a text")
    return Coll(made.left)


@known("String::pop")
def _popped(asked: Asked) -> Any:
    coll = asked.coll()
    if not asked.choose(coll.len > 0):
        return NONE
    asked.put(Coll(asked.up_to(coll.len - 1)))
    return asked.within({})


@known("String::from_utf8", "str::from_utf8", "String::from_utf8_lossy")
def _read(asked: Asked) -> Any:
    asked.way.spend(asked.coll().len)
    return asked.within({"Ok.0.len": asked.coll().len})
