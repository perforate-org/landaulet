# Data gone through again

How often it is right that a function goes through the same data again though that could be saved. The
programs say themselves what is known of them: by what each question could be answered instead, or why
it needs all, or that nothing worth the trouble is known that would do without. They are small and
were written for this, so how many are right says little of how many would be elsewhere.

What is found stands as the way to keep the data that is told with it: `table` for a hash table, `sort`
for elements in order, `ranges` for prefix sums and the like, `keep` for the result itself, `unknown`
where what each call does with the data is more than to compare. `unsettled` is what the measurements do
not tell for sure.

`cargo test -p landaulet-cli --test rescans` measures the programs again and fails if a table is no
longer what comes out.

## What it was made for

The programs are in [`rescans.py`](../../../python/examples/rescans.py). Before loops within functions
and data that changes a little were looked at, 9 of the 27 to save were missed, and 5 of the 11 others
were false alarms.

| Program | To save | Found | |
| --- | --- | --- | --- |
| `search` | yes | table | right |
| `look_up` | yes | table | right |
| `look_up_object` | yes | table | right |
| `group_sums` | yes | table | right |
| `search_in_object` | yes | table | right |
| `loops_in_one` | yes | table | right |
| `grows_between` | yes | table | right |
| `loops_in_any` | yes | table | right |
| `picks_in_one` | yes | table | right |
| `search_from_within` | yes | table | right |
| `search_by_value` | yes | table | right |
| `ranks` | yes | sort | right |
| `nearest` | yes | unknown | right |
| `greatest_below` | yes | sort | right |
| `open_spans` | yes | sort | right |
| `prefixes` | yes | sort | right |
| `distances` | yes | unknown | right |
| `in_order` | yes | keep | right |
| `range_sums` | yes | ranges | right |
| `range_minima` | yes | ranges | right |
| `farthest` | yes | unknown | right |
| `spreads` | yes | unknown | right |
| `highest_line` | yes | unknown | right |
| `least_first` | yes | keep, table | right |
| `middles` | yes | keep | right |
| `windows` | yes | keep | right |
| `sums_of_changing` | yes | keep | right |
| `polynomial` | no | unknown | WRONG: false alarm |
| `waves` | no | unknown | WRONG: false alarm |
| `checksums` | no | unknown | WRONG: false alarm |
| `scaled` | no | nothing | right |
| `written` | no | nothing | right |
| `product` | no | nothing | right |
| `product_in_one` | no | nothing | right |
| `pairs` | no | nothing | right |
| `nearest_by_bits` | no | unknown | WRONG: false alarm |
| `three_times` | no | nothing | right |
| `ends_early` | no | nothing | right |

## More of them

The programs are in [`rescans_more.py`](../../../python/examples/rescans_more.py). Those up to
`common_divisors` were tried while it was made: 4 of the 10 to save were missed at first. The others, from
`orders` on, were written after that. Of their 10 to save, 2 were missed at first: `filtered` still is, and
`sorted_queue` is found since `sort` is looked at too and what is unsettled is told.

| Program | To save | Found | |
| --- | --- | --- | --- |
| `join` | yes | table | right |
| `keys_again` | yes | keep | right |
| `search_while` | yes | table | right |
| `ranks_by_place` | yes | sort | right |
| `sums_from_start` | yes | keep | right |
| `parts_of_text` | yes | table | right |
| `two_that_add_up` | yes | table | right |
| `words_seen` | yes | table | right |
| `edges_of_nodes` | yes | table | right |
| `selection_sort` | yes | nothing | WRONG: missed |
| `warmth` | no | nothing | right |
| `knapsack` | no | nothing | right |
| `changes_between` | no | nothing | right |
| `yes_or_no_product` | no | nothing | right |
| `by_halves` | no | nothing | right |
| `common_divisors` | no | unknown | WRONG: false alarm |
| `orders` | yes | table | right |
| `filtered` | yes | nothing | WRONG: missed |
| `anagrams` | yes | table | right |
| `sorted_each_time` | yes | keep | right |
| `inventory` | yes | table | right |
| `sorted_queue` | yes | keep (unsettled) | right |
| `growing_text` | yes | keep | right |
| `dependents` | yes | unknown | right |
| `closest_pair` | yes | unknown | right |
| `rates_of_days` | yes | sort | right |
| `shortest_ways` | no | unknown | WRONG: false alarm |
| `convolution` | no | nothing | right |
| `primes` | no | nothing | right |
| `merge_sort` | no | nothing | right |
| `common_letters` | no | nothing | right |
| `main_direction` | no | nothing | right |
| `scores` | no | unknown | WRONG: false alarm |

- Each false alarm is one of `unknown`. Whether there is a quicker way to answer those is not to be told
  by what the calls are given and return, nor by how they are written, so they are told all the same,
  after the others, and say that no better way is known. Some of the programs with something to save are
  among them too: `nearest`, `distances`, `farthest`, `spreads`, `highest_line`, `dependents` and
  `closest_pair`.
- `scaled`, `written`, `pairs` and `convolution` are no false alarms, as what they write is as much as
  what they read.
- In `selection_sort` and `filtered` Python goes through the data itself and calls a function for each
  element, which is not looked at.
