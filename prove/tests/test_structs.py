"""Whether what is proved holds of the compiled program, where there is more than numbers and slices."""

from __future__ import annotations

import json
import pathlib
import random
import re
import subprocess
import tempfile
import unittest
from typing import Any

from helping import STRUCTS, prove, read, value

MAIN = """
fn main() { CALLS }
"""

# What each is called with, by the names and types of its arguments.
CALLED = {
    "matrix_total": {"rows": "Vec<Vec<u32>>", "name": "String"},
    "matrix_shown": {"rows": "Vec<Vec<u32>>", "name": "String"},
    "adds": {"xs": "&Vec<u32>", "sums": "&mut Vec<Vec<u32>>"},
    "count_all": {"sums": "&Vec<Vec<u32>>"},
    "added_then_counted": {"xs": "&Vec<u32>", "sums": "&mut Vec<Vec<u32>>"},
    "doubled": {"xs": "&Vec<u32>"},
    "drained": {"items": "Vec<u32>"},
    "evens": {"xs": "&Vec<u32>"},
    "joined": {"words": "&Vec<String>"},
    "all_pairs": {"xs": "&Vec<u32>"},
    "counts": {"xs": "&Vec<u32>"},
    "distinct": {"words": "&Vec<String>"},
    "common": {"xs": "&Vec<u32>", "ys": "&Vec<u32>"},
    "quick_and_slow": {"x": "u32"},
    "spelled": {"x": "u32", "name": "&str"},
    "reduced": {"words": "&Vec<String>"},
    "bags": {"a": "Vec<Vec<u32>>", "b": "Vec<Vec<u32>>"},
    "falling": {"xs": "&mut Vec<u32>"},
}

# There is no bound of the first three. Of the others there is one that is not found.
NOT_PROVED = {"grows", "refill", "hands_back", "quick_and_slow", "reduced"}


def counting(source: str) -> str:
    """The source with a counter at each entry and turn of a loop, and in each closure."""
    source = source.replace("//!", "//")
    source = re.sub(r"^( *(?:pub )?fn .*\{)$", r"\1 step_();", source, flags=re.MULTILINE)
    source = re.sub(r"^( *(?:for|while) .*\{)$", r"\1 step_();", source, flags=re.MULTILINE)
    for closure in reversed([*re.finditer(r"\|[\w, ]+\| ", source)]):
        start = closure.end()
        end = start + _length(source[start:])
        source = f"{source[:start]}{{ step_(); {source[start:end]} }}{source[end:]}"
    return (
        source
        + """
static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn step_() { STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
"""
    )


def _length(text: str) -> int:
    """How long the value is that it starts with."""
    depth = 0
    for at, sign in enumerate(text):
        if depth == 0 and sign in "),;":
            return at
        depth += (sign in "([{") - (sign in ")]}")
    return len(text)


def made(type_: str, chance: random.Random, sizes: dict[str, int], name: str) -> str:
    """Something of this type as Rust writes it, and how large it is."""
    plain = type_.removeprefix("&").removeprefix("mut ")
    lent = type_[: len(type_) - len(plain)]
    if plain == "u32":
        sizes[name] = chance.randrange(40)
        return f"{sizes[name]}u32"
    len_ = chance.randrange(1, 12)
    if plain in ("String", "str"):
        sizes[f"{name}.len"] = max(sizes.get(f"{name}.len", 0), len_)
        text = json.dumps("x" * len_)
        return text if plain == "str" else f"{lent}{text}.to_string()"
    sizes[f"{name}.len"] = max(sizes.get(f"{name}.len", 0), len_)
    inner = plain[4:-1]
    each = [made(inner, chance, sizes, f"{name}.each") for _ in range(len_)]
    return f"{lent}vec![{', '.join(each)}]"


def runs(count: int) -> tuple[list[str], list[tuple[str, dict[str, int]]]]:
    chance = random.Random(5)
    calls, given = [], []
    for name, types in CALLED.items():
        for _ in range(count):
            sizes: dict[str, int] = {}
            args = [made(type_, chance, sizes, it) for it, type_ in types.items()]
            calls.append(
                f"STEPS.store(0, std::sync::atomic::Ordering::Relaxed); {name}({', '.join(args)}); "
                'println!("{STEPS:?}");'
            )
            given.append((name, {it: size for it, size in sizes.items() if "each.each" not in it}))
    return calls, given


class Structs(unittest.TestCase):
    answers: dict[str, Any]

    @classmethod
    def setUpClass(cls) -> None:
        program = read(STRUCTS)
        found = prove(program, list(program.functions))
        cls.answers = {name.rsplit("::", 1)[-1]: it for name, it in found.items()}

    def test_what_is_proved(self) -> None:
        for name in {*CALLED, "total", "traces", "copies", "drain"} - NOT_PROVED:
            with self.subTest(name):
                self.assertIn("proved", self.answers[name])

    def test_what_is_not(self) -> None:
        for name in NOT_PROVED:
            with self.subTest(name):
                self.assertNotIn("proved", self.answers[name])

    def test_bounds_hold_of_the_compiled_program(self) -> None:
        calls, given = runs(25)
        with tempfile.TemporaryDirectory() as out:
            source = pathlib.Path(out, "counting.rs")
            source.write_text(
                counting(STRUCTS.read_text()) + MAIN.replace("CALLS", "\n".join(calls))
            )
            program = str(source.with_suffix(""))
            command = ["rustc", "--edition=2024", "-Awarnings", "-Coverflow-checks=off"]
            subprocess.run([*command, "-o", program, str(source)], check=True)
            ran = subprocess.run([program], capture_output=True, text=True, check=True, timeout=60)
        steps = list(map(int, ran.stdout.split()))
        self.assertEqual(len(steps), len(given))
        for (name, sizes), taken in zip(given, steps, strict=True):
            self.assertGreater(taken, 0)
            if proved := self.answers[name].get("proved"):
                self.assertLessEqual(taken, value(proved["bound"], sizes), (name, sizes, proved))


if __name__ == "__main__":
    unittest.main()
