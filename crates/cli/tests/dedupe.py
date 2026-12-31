"""A function whose work is done by what is built in, which only Valgrind counts."""

from landaulet import Bench, Inputs, Suite, at, cost


@cost("n")
def dedupe(xs):
    """Few are different in what it is measured on."""
    seen = []
    for x in xs:
        if x not in seen:
            seen.append(x)
    return seen


suite = Suite()
inputs = Inputs(at("n", [32, 64, 128, 256]), lambda n: ([x * 5 % 8 for x in range(n)],))
suite.add(Bench(dedupe, inputs, rounds=1))

if __name__ == "__main__":
    suite.main()
