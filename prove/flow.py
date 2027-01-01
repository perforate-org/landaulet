"""Where the blocks of a function lead, and what is still needed there."""

from __future__ import annotations

import re
from collections.abc import Mapping

from function import START, Function
from kinds import UNIT

NUMBERS = {f"{sign}{bits}" for sign in "ui" for bits in ("size", 8, 16, 32, 64, 128)}


LOCAL = re.compile(r"(?<![\w])_\d+\b")


ASSIGNED = re.compile(r"(_\d+) = (.*)")


COMPARED = re.compile(r"(Lt|Le|Gt|Ge|Eq|Ne)\(")


READS_ELEMENT = re.compile(r"\)\[|as Index<usize>>|::pop\(|as Some\)\.0: &")


def next_blocks(function: Function, block: str) -> list[str]:
    """Where a block goes on. What is done while a panic unwinds is left out."""
    last = function.blocks[block][-1]
    _, arrow, to = last.partition(" -> ")
    to = re.sub(r"unwind[^\],]*", "", to if arrow or not last.startswith("goto") else last)
    return [it for it in re.findall(r"bb\d+", to) if it in function.blocks]


def heads(function: Function) -> list[str]:
    """The blocks that some block goes back to. Every cycle has one."""
    done: set[str] = set()
    heads: set[str] = set()
    path = [(START, iter(next_blocks(function, START)))]
    while path:
        block, to = path[-1]
        done.add(block)
        following = next(to, None)
        if following is None:
            path.pop()
        elif any(following == it for it, _ in path):
            heads.add(following)
        elif following not in done:
            path.append((following, iter(next_blocks(function, following))))
    return sorted(heads, key=lambda it: int(it[2:]))


def live_at(function: Function) -> dict[str, set[str]]:
    used, set_ = {}, {}
    for block, code in function.blocks.items():
        used[block], set_[block] = _used(code)
    live: dict[str, set[str]] = {block: set() for block in function.blocks}
    changed = True
    while changed:
        changed = False
        for block in function.blocks:
            after = set().union(*(live[it] for it in next_blocks(function, block)))
            now = used[block] | (after - set_[block])
            changed |= now != live[block]
            live[block] = now
    return live


def _used(code: list[str]) -> tuple[set[str], set[str]]:
    """What a block reads that it did not set before, and what it sets."""
    used: set[str] = set()
    set_: set[str] = set()
    for line in code:
        assigned = ASSIGNED.match(line)
        read_ = (
            {"_0"} if line == "return" else set(LOCAL.findall(assigned[2] if assigned else line))
        )
        used |= read_ - set_
        if assigned:
            set_.add(assigned[1])
    return used, set_


def telling(function: Function) -> set[str]:
    """What a branch or a call depends on, without the elements of slices.

    It only chooses which sizes a bound may speak of: too few lose a proof, and make no false one.
    """
    made = _made_of(function)
    elements = _elements(function, made)
    asked: set[str] = set()
    for line in function.statements():
        call = re.match(r".* = .*?\(((?:copy|move|const) .*)\) -> ", line)
        if line.startswith("switchInt") or "::next(" in line:
            asked |= set(LOCAL.findall(line))
        elif call:
            asked |= set(LOCAL.findall(call[1]))
    return _closed(asked, made) - elements


def _made_of(function: Function) -> dict[str, set[str]]:
    made: dict[str, set[str]] = {}
    for line in function.statements():
        if assigned := ASSIGNED.match(line):
            made.setdefault(assigned[1], set()).update(LOCAL.findall(assigned[2]))
    return made


def _elements(function: Function, made: dict[str, set[str]]) -> set[str]:
    """The numbers that come from the elements of slices. A comparison with one tells no size."""
    lines = [it for it in map(ASSIGNED.match, function.statements()) if it]
    reads = {line[1] for line in lines if READS_ELEMENT.search(line[2])}
    elements = {it for it in reads if _is_number(function, it)}
    while True:
        more = {it for it, of in made.items() if of & elements and _is_number(function, it)}
        if more <= elements:
            break
        elements |= more
    for line in lines:
        if COMPARED.match(line[2]) and made[line[1]] & elements:
            made[line[1]] = set()
    return elements


def _is_number(function: Function, local: str) -> bool:
    type_ = function.types.get(local, UNIT).behind
    return (type_.args[0] if type_.name == "Option" else type_).behind.name in NUMBERS


def _closed(start: set[str], made: Mapping[str, set[str]]) -> set[str]:
    while True:
        more = start.union(*(made.get(it, set()) for it in start))
        if more == start:
            return start
        start = more
