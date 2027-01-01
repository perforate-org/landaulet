"""Reads the MIR that ``rustc --emit=mir`` prints: functions as blocks of plain statements.

MIR is what the compiler makes of Rust before it optimizes: every type is known, and ``for``, ``+=``
and methods are spelled out. What is not understood here is found out later, when it is run.
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping
from dataclasses import dataclass, field

START = "bb0"

# The numbers that are understood, with their bits. Landaulet counts on 64-bit machines.
BITS = {"usize": 64, "u64": 64, "u32": 32, "u16": 16, "u8": 8}

LOCAL = re.compile(r"_\d+")
ASSIGNED = re.compile(r"(_\d+) = (.*)")
COMPARED = re.compile(r"(Lt|Le|Gt|Ge|Eq|Ne)\(")
READS_ELEMENT = re.compile(r"\)\[|as Index<usize>>|::pop\(|as Some\)\.0: &")


@dataclass
class Function:
    name: str
    args: list[str]
    types: dict[str, str]
    returns: str
    blocks: dict[str, list[str]]
    # What the source calls them.
    names: dict[str, str]
    # Where loops begin, and what is still needed at the start of each block.
    heads: list[str] = field(default_factory=list)
    live: dict[str, set[str]] = field(default_factory=dict)
    # What decides how long a run is.
    telling: set[str] = field(default_factory=set)

    @property
    def cuts(self) -> list[str]:
        """Where pieces of it start: the entry and the heads of its loops."""
        return [START, *self.heads]

    def needed(self, at: str) -> list[str]:
        """The locals that matter from there on. One of the type ``()`` never does."""
        live = (it for it in self.live[at] if self.types[it] != "()")
        return self.args if at == START else sorted(live, key=lambda it: int(it[1:]))

    def called(self, size: str) -> str:
        """A size as the source has it: ``xs.len`` for ``_1.len``."""
        local, *rest = size.split(".")
        return ".".join([self.names.get(local, local), *rest])

    def statements(self) -> Iterable[str]:
        return (line for block in self.blocks.values() for line in block)


def read(text: str) -> tuple[dict[str, Function], list[str]]:
    """The functions in it, and the names of those that are none by themselves, such as methods."""
    functions, others = {}, []
    for found in re.finditer(
        r"^fn (.+?)\((_1.*?|)\) -> (.*?) \{\n(.*?)^\}", text, re.MULTILINE | re.DOTALL
    ):
        name, args, returns, body = found.groups()
        if re.fullmatch(r"[\w:]+", name):
            functions[name] = _function(name, args, returns, body)
        else:
            others.append(name)
    return functions, others


def _function(name: str, args: str, returns: str, body: str) -> Function:
    types = {"_0": returns, **dict(re.findall(r"(_\d+): (.+?)(?=, _\d+: |$)", args))}
    count = len(types) - 1
    types.update(re.findall(r"let (?:mut )?(_\d+): (.*?);", body))
    names: dict[str, str] = {}
    for called, local in re.findall(r"debug (\w+) => (_\d+);", body):
        names.setdefault(local, called)
    blocks = {}
    for block, code in re.findall(
        r"^    (bb\d+): \{\n(.*?)^    \}", body, re.MULTILINE | re.DOTALL
    ):
        blocks[block] = [line.strip().rstrip(";") for line in code.strip().split("\n")]
    args_ = [f"_{at}" for at in range(1, count + 1)]
    function = Function(name, args_, types, returns, blocks, names)
    function.heads = _heads(function)
    function.live = _live(function)
    function.telling = _telling(function)
    return function


def next_blocks(function: Function, block: str) -> list[str]:
    """Where a block goes on. What is done while a panic unwinds is left out."""
    last = function.blocks[block][-1]
    _, arrow, to = last.partition(" -> ")
    to = re.sub(r"unwind[^\],]*", "", to if arrow or not last.startswith("goto") else last)
    return [it for it in re.findall(r"bb\d+", to) if it in function.blocks]


def _heads(function: Function) -> list[str]:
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


def _live(function: Function) -> dict[str, set[str]]:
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


def _telling(function: Function) -> set[str]:
    """What a branch or a call depends on, without the elements of slices.

    It only chooses which sizes a bound may speak of: too few lose a proof, and make no false one.
    """
    made = _made_of(function)
    elements = _elements(function, made)
    asked: set[str] = set()
    for line in function.statements():
        call = re.match(r"_\d+ = \w+\((.*)\) -> ", line)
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
    elements = {line[1] for line in lines if READS_ELEMENT.search(line[2])}
    while True:
        more = {it for it, of in made.items() if of & elements and function.types.get(it) in BITS}
        if more <= elements:
            break
        elements |= more
    for line in lines:
        if COMPARED.match(line[2]) and made[line[1]] & elements:
            made[line[1]] = set()
    return elements


def _closed(start: set[str], made: Mapping[str, set[str]]) -> set[str]:
    while True:
        more = start.union(*(made.get(it, set()) for it in start))
        if more == start:
            return start
        start = more
