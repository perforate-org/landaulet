# Proofs of how orders are compared

`Order` and `Cost` in `crates/core` decide what landaulet reports: whether a cost grows faster than was
declared, and what a caller costs that calls others. These are proofs in [Lean](https://lean-lang.org),
with [Mathlib](https://github.com/leanprover-community/mathlib4) for the real numbers, that the rules
they follow are right.

| Theorem | What it says | In Rust |
| --- | --- | --- |
| `is_within_is_right` | If each term of an order is covered by the bound, it is `O` of the bound | `Order::is_within` |
| `is_within_finds_all` | With one size, it is `O` of the bound only if each term is covered | `Order::is_within` |
| `reduced_is_the_order` | Taking out the terms that the others outgrow changes nothing | `Order::from_iter` |
| `cost_within_order` | A cost is `O` of its order, also if it has terms that take off | `Cost::order` |
| `order_within_cost` | The order is `O` of the cost, up to a constant, if none takes off | `Cost::order` |
| `cost_add`, `cost_mul`, `sqrt_term`, `log2_term`, `power_of_cost` | The value is the sum, the product, the root and so on | `Cost::plus`, `times`, `sqrt`, `log2`, `substitute` |

`O` is meant for sizes that are large enough, all of them together.

What the proofs do not say:

- That the Rust code does what the rules say. The definitions here are written after it, and each names
  the function that it stands for. The tests in `crates/core/tests` compare the code itself with values.
- That `is_within` finds every order that is within another if there is more than one size. For
  powers of two sizes a random test compares it with the values, and for three or more sizes tests
  check convex-hull containment; the completeness proof (`is_within_finds_all`) is for one size.
- Anything about a program that is measured. That a function costs `O(n)` is found from measurements,
  which no proof can replace.

`./check.sh` checks them. `lake exe cache get` before it saves an hour, as it fetches Mathlib compiled.
