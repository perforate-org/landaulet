# Leaning on what is not declared

How often it is right that a function costs what it declares only because one that it calls costs less
than it declares, or because no input measured makes the call. The callers are in
[`leaning.rs`](../examples/leaning.rs), which says of each what is known. They are small and were
written for this, so how many are right says little of how many would be elsewhere.

`unpromised` is found where the calls cost less than is declared for them, and `unmeasured` where a call is
in the machine code but no input makes it.

`cargo test -p landaulet-cli --test leaning` measures them again and fails if the table is no longer
what comes out.

| Caller | Leans | Found | |
| --- | --- | --- | --- |
| `finds_first` | on less than declared | unpromised | right |
| `length_in_loop` | on less than declared | unpromised | right |
| `by_helper` | on less than declared | unpromised | right |
| `once` | on less than declared | unpromised | right |
| `first_in_loop` | no | nothing | right |
| `halves` | no | nothing | right |
| `chunks` | no | nothing | right |
| `says_so` | no | nothing | right |
| `seldom` | on not calling it | unmeasured | right |
| `by_halves` | no | nothing | right |
| `sums` | on less than declared | unpromised | right |
| `names_it` | no | nothing | right |
| `recurs` | no | nothing | right |
| `soon_in_loop` | on less than declared | unpromised | right |
| `calls_put_in` | on less than declared | nothing | WRONG: missed |
| `square` | no | nothing | right |

The one missed calls a function that the compiler puts into it, so there is no call left to see.
