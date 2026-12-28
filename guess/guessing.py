"""What a guesser does: a program that ``landaulet measure --guess`` runs to learn which of the known
problems a function solves.

It reads ``{"problems": {name: what it is}, "functions": {name: code}}`` as JSON from standard input
and prints ``{function: {"problem": name, "probability": p}}``, without the functions that solve none
of them. A program in any language can be one. In Python, only how to ask the model is left to
write: see ``systemone.py``.
"""

from __future__ import annotations

import itertools
import json
import sys
from collections.abc import Callable, Mapping
from concurrent.futures import ThreadPoolExecutor

QUESTION = (
    "Which problem does this function solve? What counts is what it returns or changes, "
    "however slowly it does so."
)
NOTHING = "nothing"
NOTHING_MEANS = "does something else than all of these"

# How many functions to ask about side by side.
AT_ONCE = 8

# How many of a group go on to the last question.
KEPT = 3

# Takes the code and what may be chosen, with what each is, and tells how probable each is.
Ask = Callable[[str, Mapping[str, str]], Mapping[str, float]]


def guess(
    ask: Ask, code: str, problems: Mapping[str, str], most: int = 255
) -> tuple[str, float]:
    """The problem that the code solves, or ``NOTHING``, and how probable that is.

    ``most`` is how many options the model can choose among: more problems are asked in groups, and
    then the best of each. Such models lean towards what they read first, so all is asked in both
    orders. An answer that depends on the order is none.
    """
    options = [*problems.items(), (NOTHING, NOTHING_MEANS)]
    answers = [_ask_all(ask, code, order, most) for order in (options, options[::-1])]
    chosen = {max(answer, key=answer.__getitem__) for answer in answers}
    if len(chosen) > 1:
        return NOTHING, 0.0
    (choice,) = chosen
    return choice, min(answer[choice] for answer in answers)


def _ask_all(
    ask: Ask, code: str, options: list[tuple[str, str]], most: int
) -> Mapping[str, float]:
    if len(options) <= most:
        return ask(code, dict(options))
    nothing = (NOTHING, NOTHING_MEANS)
    # It stays on its side of the others.
    place = 0 if options[0] == nothing else most
    rest = iter([option for option in options if option != nothing])
    best = []
    while group := list(itertools.islice(rest, most - 1)):
        asked = group.copy()
        asked.insert(place, nothing)
        answer = ask(code, dict(asked))
        kept = sorted(group, key=lambda option: -answer[option[0]])[:KEPT]
        best += [option for option in group if option in kept]
    best.insert(place if place == 0 else len(best), nothing)
    if len(best) >= len(options):
        raise ValueError(f"a model that chooses among {most} is no use here")
    return _ask_all(ask, code, best, most)


def main(ask: Ask, most: int = 255) -> None:
    asked = json.load(sys.stdin)
    functions = asked["functions"]
    with ThreadPoolExecutor(AT_ONCE) as pool:
        told = pool.map(lambda code: guess(ask, code, asked["problems"], most), functions.values())
        guesses = {
            name: {"problem": problem, "probability": probability}
            for name, (problem, probability) in zip(functions, told)
            if problem != NOTHING
        }
    json.dump(guesses, sys.stdout)
