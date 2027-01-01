# Functions that give a secret away

How often landaulet is right about a function that declares `constant_time`. The functions were written
for this, and who wrote them knew what landaulet looks at, so how many are right says little of how many
would be elsewhere.

A function gives its secret away if, on two inputs that differ in nothing else, other instructions run,
memory is read or written in another place, or other numbers are divided. Whether that is so was decided
from the source before landaulet was asked.

`cargo test --release -p landaulet-cli --test secrets` looks at the functions again and fails if anything
else comes out than what stands here as found.

## What it was made for

These are in [`secrets.rs`](../examples/secrets.rs).

| Function | Gives it away | Found | |
| --- | --- | --- | --- |
| `equal_up_to_the_first_other` | yes | yes | way |
| `equal_slices` | yes | yes | way, place |
| `equal_in_all` | no | no |  |
| `substitute` | yes | yes | place |
| `substitute_by_reading_all` | no | no |  |
| `power` | yes | yes | way |
| `power_always` | no | no |  |
| `compress` | yes | yes | division |
| `compress_by_shifting` | no | no |  |

## What was written later

These are in [`secrets_more.rs`](../examples/secrets_more.rs). The first 22 were written once all of the
above was right, and the other 10 once what those had shown was put right.

| | Give it away | of these found | not told | missed | Do not | of these right | not told | false alarms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| at first | 18 | 13 | 4 | 1 | 14 | 7 | 7 | 0 |
| now | 18 | 18 | 0 | 0 | 14 | 14 | 0 | 0 |

"Now" says how well landaulet does on what it was put right for, and "at first" on what it had not seen.
What was not told at first has the reason behind it.

| Function | Gives it away | Found | At first |
| --- | --- | --- | --- |
| `opens` | yes | yes | not told: secrets within elements of a list were not seen |
| `count_bits` | yes | yes | the same |
| `without_padding` | yes | yes | the same |
| `hexadecimal` | yes | yes | the same |
| `is_below` | yes | yes | the same |
| `power_from_first` | yes | yes | the same |
| `rights` | yes | yes | not told: where the parameter is was not known |
| `middle` | yes | yes | the same |
| `messages` | yes | yes | not told: memory lay elsewhere each time |
| `remainders` | yes | yes | the same |
| `sampled` | yes | yes | the same |
| `strength` | yes | yes | the same |
| `with_back_door` | yes | yes | missed |
| `same_words` | no | no | the same |
| `chosen` | no | no | not told: where the parameter is was not known |
| `encrypted` | no | no | not told: memory lay elsewhere each time |
| `ladder` | no | no | the same |
| `product` | no | no | not told: it took too long |
| `authenticated` | no | no | not told: memory lay elsewhere each time |
| `masked` | no | no | the same |
| `in_capitals` | no | no | the same |
| `balance` | no | no | not told: where the parameter is was not known |
| `is_allowed` | yes | yes | the same |
| `power_by_windows` | yes | yes | the same |
| `inverses` | yes | yes | the same |
| `verified` | yes | yes | not told: where the parameter is was not known |
| `as_text` | yes | yes | the same |
| `power_by_windows_from_all` | no | no | the same |
| `tagged` | no | no | not told: where the parameter is was not known |
| `sum` | no | no | the same |
| `swapped` | no | no | the same |
| `shared_out` | no | no | not told: memory lay elsewhere each time |

`with_back_door` treats a single one of four thousand million keys otherwise. It is found since the
numbers that stand in the instructions that ran are tried as secrets too. Where what is rare is not
written down, as with two bytes that are to have a certain sum, it still is a matter of luck.
