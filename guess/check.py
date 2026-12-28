"""Tells how often a guesser is right: ``python3 check.py python3 systemone.py``."""

from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).parent


def cases() -> list[tuple[str, str]]:
    """The problem of each function, and its code."""
    text = (HERE / "functions.py").read_text()
    found = re.findall(r"^# (\w+)\n(def .*?)(?=\n\n\n|\Z)", text, re.DOTALL | re.MULTILINE)
    return [(problem, code.strip()) for problem, code in found]


def problems() -> dict[str, str]:
    known = json.loads((HERE.parent / "crates/cli/advice/problems.json").read_text())
    return {it["problem"].partition("(")[0]: it["means"] for it in known}


def main(command: list[str]) -> None:
    asked = cases()
    functions = {str(at): code for at, (_, code) in enumerate(asked)}
    told = subprocess.run(
        command,
        input=json.dumps({"problems": problems(), "functions": functions}),
        stdout=subprocess.PIPE,
        text=True,
        check=True,
    )
    guesses = json.loads(told.stdout)
    rows = []
    for at, (problem, _) in enumerate(asked):
        guess = guesses.get(str(at), {"problem": "nothing", "probability": 0.0})
        rows.append((problem, guess["problem"], guess["probability"]))
        print(f"{problem:32} {guess['problem']:32} {guess['probability']:.2f}")
    print("\nsaid from   right  wrong  of", sum(problem != "nothing" for problem, *_ in rows))
    for least in (0.0, 0.5, 0.7, 0.8, 0.9, 0.95):
        said = [row for row in rows if row[1] != "nothing" and row[2] >= least]
        right = sum(problem == guess for problem, guess, _ in said)
        print(f"{least:9.2f}   {right:5}  {len(said) - right:5}")


if __name__ == "__main__":
    main(sys.argv[1:])
