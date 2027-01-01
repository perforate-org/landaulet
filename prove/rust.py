"""Proves how many steps functions in Rust take at most: a program that ``landaulet prove`` runs.

It reads ``{"source": path, "only": name or null, "measured": {name: [orders]}}`` as JSON from standard
input. The source is a file in Rust, MIR as ``rustc --emit=mir`` writes it, or the directory of a
package. An order is a formula, as ``xs.len * log2(xs.len)``, and is looked for first. It prints for
each function one of

- ``{"proved": {"bound": formula}}``: it takes no more steps, for sizes of 1 or more. A step is the
  entry of a function, a turn of a loop, or a part of a call of the standard library;
- ``{"endless": {"input": text}}``: given this it never ends, which a run showed;
- ``{"unproved": {"tried": {formula: why not}}}``;
- ``{"unsupported": {"why": text}}``.

A program in any language, for any language, can be one.
"""

from __future__ import annotations

import json
import os
import pickle
import subprocess
import sys
import tempfile
import time
from concurrent.futures import (
    FIRST_COMPLETED,
    Executor,
    Future,
    ProcessPoolExecutor,
    wait,
)
from multiprocessing import get_context
from pathlib import Path
from trace import Inputs, Trace, sample
from typing import Any

import mir
from generics import Recipe
from names import Names
from plan import plan, search
from program import Program
from proved import Proved
from prover import Prover
from sources import Sources
from structure import behind
from values import Needs, Unsupported
from writing import written

# How long to look for the bound of one function.
SECONDS = float(os.environ.get("PROVE_SECONDS", "60"))

# Sums wrap in MIR like this, as they do in a release. Where they panic instead, a run is only shorter.
FLAGS = ["--emit=mir", "-Coverflow-checks=off", "-Cdebug-assertions=off"]

# Small runs show what coefficients have to be, larger ones which families cannot be.
INPUTS = [Inputs(60, 9, 3000), Inputs(12, 30, 3000), Inputs(12, 220, 6000, kept=0)]

Answer = dict[str, Any]


def emitted(source: Path) -> str:
    """The MIR of a source."""
    if source.suffix == ".mir":
        return source.read_text()
    with tempfile.TemporaryDirectory() as out:
        if source.is_dir():
            command = ["cargo", "rustc", "--quiet", "--lib", f"--target-dir={out}"]
            command += [f"--manifest-path={source / 'Cargo.toml'}", "--", *FLAGS]
        else:
            command = ["rustc", "--edition=2024", "--crate-type=lib", "--crate-name=source"]
            command += ["--cap-lints=allow", f"--out-dir={out}", *FLAGS, str(source)]
        if subprocess.run(command, stdout=sys.stderr, check=False).returncode:
            raise SystemExit(f"{source}: does not compile")
        # Cargo may leave that of other crates beside it, in `deps` as well: theirs was not asked for.
        found = sorted(Path(out).rglob("*.mir"), key=lambda it: it.stat().st_mtime)
        if not found:
            raise SystemExit(f"{source}: the compiler wrote no MIR")
        return found[-1].read_text()


def program(source: Path) -> Program:
    """What a source holds."""
    text = emitted(source)
    names = Names(text)
    sources = Sources(source)
    functions = mir.read(text, names, sources.item)
    made = Program(functions=functions, names=names, sources=sources, constants=mir.constants(text))
    made.others = mir.other_constants(text, names)
    for function in functions.values():
        for of, part in function.fields:
            made.seen.setdefault(behind(of), {}).setdefault(part.at, part.type)
    return made


def prove(made: Program, name: str, orders: list[str]) -> tuple[Answer, Proved | None]:
    until = time.monotonic() + SECONDS
    function = made.functions[name]
    try:
        prover, tried = Prover(made, name, lambda: _runs(made, name)), {}
        # A search takes long, and only finds a better bound where there is a loop or recursion.
        found = None if prover.has_loops else prover.counted()
        if found is None:
            if endless := [it.given for it in prover.traces if it.is_endless]:
                return {"endless": {"input": min(map(_shown, endless), key=len)}}, None
            found, tried = search(prover, plan(function, orders), until)
        found = found or prover.counted()
    except (Unsupported, RecursionError) as error:
        return {"unsupported": {"why": str(error)}}, None
    if found is None:
        return {"unproved": {"tried": tried}}, None
    return {"proved": {"bound": written(found.bound, found.base, function.called)}}, found


def _runs(made: Program, name: str) -> list[Trace]:
    return [it for inputs in INPUTS for it in sample(made, name, inputs)]


def _shown(endless: dict[str, Any]) -> str:
    return ", ".join(f"{name} = {json.dumps(value)}" for name, value in endless.items())


class Proving:
    """Proves what is asked for, and before it what that turns out to need."""

    def __init__(self, made: Program, measured: dict[str, list[str]], pool: Executor) -> None:
        self._made, self._measured, self._pool = made, measured, pool
        self.answers: dict[str, Answer] = {}
        # What is proved, as it is sent to the processes, which read each but once.
        self._sent: dict[str, bytes] = {}
        self._waiting: dict[str, str] = {}
        self._running: dict[Future[Any], str] = {}
        self._recipes: dict[str, Recipe] = {}

    def all(self, asked: list[str]) -> dict[str, Answer]:
        for name in asked:
            self._begin(name)
        while self._running:
            done, _ = wait(self._running, return_when=FIRST_COMPLETED)
            for it in done:
                self._end(self._running.pop(it), it)
        rest = {"unsupported": {"why": "functions that call each other"}}
        return {it: self.answers.get(it, rest) for it in asked}

    def _begin(self, name: str) -> None:
        if name in self.answers or name in self._waiting or name in self._running.values():
            return
        # A driver may name a function without the modules that it is in.
        last = name.split("::")[-1]
        orders = self._measured.get(name) or self._measured.get(last, [])
        given = (name, orders, dict(self._sent), dict(self._recipes))
        self._running[self._pool.submit(_prove, *given)] = name

    def _end(self, name: str, done: Future[Any]) -> None:
        answer, found, needs, recipes = done.result()
        self._recipes |= recipes
        if needs is not None:
            self._need(name, needs)
            return
        self.answers[name] = answer
        if found:
            self._sent[name] = pickle.dumps(found)
        self._release(name)

    def _need(self, name: str, needs: str) -> None:
        """Waits for what is needed, if that can be known."""
        if needs in self.answers:
            if needs in self._sent:
                self._begin(name)
            else:
                why = f"it calls `{needs}`, for which there is no bound"
                self.answers[name] = {"unsupported": {"why": why}}
                self._release(name)
            return
        self._waiting[name] = needs
        self._begin(needs)

    def _release(self, name: str) -> None:
        for it in [it for it, for_ in self._waiting.items() if for_ == name]:
            del self._waiting[it]
            self._begin(it)


def _prove(
    name: str,
    orders: list[str],
    proved: dict[str, bytes],
    recipes: dict[str, Recipe],
) -> Any:
    """The answer for one function, or the name of another that has to be known before."""
    made = _HERE[0]
    made.proved |= {it: pickle.loads(data) for it, data in proved.items() if it not in made.proved}
    for it in recipes.values():
        made.instance(made.functions[it.of], dict(it.stands))
    try:
        return *prove(made, name, orders), None, made.recipes
    except Needs as error:
        return None, None, str(error), made.recipes


# The program, in each process that proves something of it.
_HERE: list[Program] = []


def prove_all(made: Program, asked: list[str], measured: dict[str, list[str]]) -> dict[str, Answer]:
    """What can be said of each function, those that another calls before it."""
    _HERE[:] = [made]
    with ProcessPoolExecutor(mp_context=get_context("fork")) as pool:
        return Proving(made, measured, pool).all(asked)


def main() -> None:
    asked = json.load(sys.stdin)
    made = program(Path(asked["source"]))
    only = asked.get("only")
    names = [it for it in made.functions if only in (None, it)]
    json.dump(prove_all(made, names, asked.get("measured", {})), sys.stdout)


if __name__ == "__main__":
    main()
