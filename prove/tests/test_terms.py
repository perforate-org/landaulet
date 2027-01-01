from __future__ import annotations

import unittest
from fractions import Fraction

import helping
import z3

from lemmas import Lemmas
from terms import Family, Of, Term, exactly, total
from writing import written

NUMBERS = [*range(-2, 10), 2**63 - 1, 2**63, 2**64 - 1]


def broken(kinds: list[Of], a: int, b: int, base: Fraction | None) -> list[str]:
    """What z3 is told of these functions that is not so for these two numbers."""
    lemmas = Lemmas(base, [z3.Int("a"), z3.Int("b")])
    numbers = {"a": a, "b": b}
    pairs = [(z3.Int(name), z3.IntVal(x)) for name, x in numbers.items()]
    for of in kinds:
        for name, x in numbers.items():
            # Taken by something too, of which there are lemmas of their own.
            by = ("c",) if of is not Of.POWER else ()
            term = lemmas.term(Term(by, of.value, (name,)), {name: z3.Int(name), "c": z3.IntVal(3)})
            made = next(it for it in _unknown(term) if not it.children() and "!" in str(it))
            value = exactly(of, x, base) if of is not Of.POWER or x >= 0 else Fraction(0)
            number = z3.RealVal(str(value)) if of is Of.POWER else z3.IntVal(value)
            pairs.append((made, number))
    facts = lemmas.facts() + (lemmas.table(None) if max(a, b) < 20 or not base else [])
    is_so = [z3.simplify(z3.substitute(it, *pairs)) for it in facts]
    # A table for powers is only of numbers from 0 on.
    return [
        str(it) for it, so in zip(facts, is_so) if z3.is_false(so) and not (base and min(a, b) < 0)
    ]


def _unknown(term: object) -> list[object]:
    return [term, *(it for child in term.children() for it in _unknown(child))]


class Terms(unittest.TestCase):
    def test_what_z3_is_told_is_so(self) -> None:
        for a in NUMBERS:
            for b in NUMBERS:
                self.assertEqual(broken([Of.BITS, Of.CEILING], a, b, None), [], (a, b))
                self.assertEqual(broken([Of.ROOT], a, b, None), [], (a, b))
                if max(a, b) < 20:
                    self.assertEqual(broken([Of.POWER], a, b, Fraction(1619, 1000)), [], (a, b))

    def test_what_is_written_is_no_lower(self) -> None:
        for of in (Of.BITS, Of.CEILING, Of.ROOT):
            for by in (Fraction(7, 3), Fraction(-7, 3)):
                formula = {Term(("n",), of.value, ("n",)): by, Term(): Fraction(1, 3)}
                text = written(formula, None, str)
                for n in range(1, 70):
                    least = float(total(formula, {"n": n}, None))
                    self.assertGreaterEqual(helping.value(text, {"n": n}) + 1e-9, least, text)

    def test_names(self) -> None:
        self.assertEqual(str(Family(2, (Of.BITS,))), "n^2 * log2(n)")
        self.assertEqual(str(Family()), "1")


if __name__ == "__main__":
    unittest.main()
