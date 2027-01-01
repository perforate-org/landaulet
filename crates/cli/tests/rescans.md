# Data gone through again

How often it is right that a function goes through the same data again though that could be saved. The
programs say themselves what is known of them: by what each question could be answered instead, or why
it needs all, or that nothing worth the trouble is known that would do without. They are small and
were written for this, so how many are right says little of how many would be elsewhere.

What is found stands as the way to keep the data that is told with it: `table` for a hash table, `sort`
for elements in order, `ranges` for prefix sums and the like, `keep` for the result itself. Where what
each call does with the data is more than to compare, it is the name of the problem in
[`problems.json`](../advice/problems.json) that the calls solve together, or `unknown`. `unsettled` is what the measurements do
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
| `nearest` | yes | nearest_number | right |
| `greatest_below` | yes | sort | right |
| `open_spans` | yes | sort | right |
| `prefixes` | yes | sort | right |
| `distances` | yes | sums_of_distances | right |
| `in_order` | yes | keep | right |
| `range_sums` | yes | ranges | right |
| `range_minima` | yes | ranges | right |
| `farthest` | yes | farthest_number | right |
| `spreads` | yes | sums_of_polynomials | right |
| `highest_line` | yes | least_of_lines | right |
| `least_first` | yes | keep, table | right |
| `middles` | yes | keep | right |
| `windows` | yes | keep | right |
| `sums_of_changing` | yes | keep | right |
| `polynomial` | no | values_of_polynomial | WRONG: false alarm |
| `waves` | no | sums_of_waves | WRONG: false alarm |
| `checksums` | no | unknown | WRONG: false alarm |
| `scaled` | no | nothing | right |
| `written` | no | nothing | right |
| `product` | no | nothing | right |
| `product_in_one` | no | nothing | right |
| `pairs` | no | nothing | right |
| `nearest_by_bits` | no | nearest_by_bits | right: said to need all |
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
| `common_divisors` | no | sums_of_divisors | WRONG: false alarm |
| `orders` | yes | table | right |
| `filtered` | yes | nothing | WRONG: missed |
| `anagrams` | yes | table | right |
| `sorted_each_time` | yes | keep | right |
| `inventory` | yes | table | right |
| `sorted_queue` | yes | keep (unsettled) | right |
| `growing_text` | yes | keep | right |
| `dependents` | yes | holding | right |
| `closest_pair` | yes | nearest_number | right |
| `rates_of_days` | yes | sort | right |
| `shortest_ways` | no | unknown | WRONG: false alarm |
| `convolution` | no | nothing | right |
| `primes` | no | nothing | right |
| `merge_sort` | no | nothing | right |
| `common_letters` | no | nothing | right |
| `main_direction` | no | nothing | right |
| `scores` | no | unknown | WRONG: false alarm |

## What is more than to compare

The programs are in [`rescans_asked.py`](../../../python/examples/rescans_asked.py). They were written
once it was told which problem such calls solve, in other words than those that it was made for. Of the
11 whose problem is in the list, 10 were known at once. `nearest_shops` was not, as it gives two
variables their values in one line, and is since that is read too.

| Program | To save | Found | |
| --- | --- | --- | --- |
| `nearest_shops` | yes | nearest_in_plane | right |
| `reaches` | yes | farthest_in_plane | right |
| `widths` | yes | farthest_along | right |
| `strongest_pair` | yes | greatest_xor | right |
| `densest` | yes | sums_of_gaussians | right |
| `best_slope` | yes | sums_of_polynomials | right |
| `cheapest_offers` | yes | least_of_lines | right |
| `best_school` | yes | sums_of_distances | right |
| `best_liked` | yes | holding | right |
| `clipped` | yes | unknown | right |
| `alike` | no | nearest_by_bits | right: said to need all |
| `colours` | no | nearest_vector | right: said to need all |
| `settled` | no | unknown | WRONG: false alarm |
| `shared` | no | unknown | WRONG: false alarm |

- Five of the false alarms are `unknown`: `checksums`, `shortest_ways`, `scores` and `settled`, where
  each step goes by what came of the one before, and `shared`. Whether there is a quicker way to
  answer those is not to be told by what the calls are given and return, nor by how they are written, so
  they are told all the same, after the others, and say that no better way is known. `clipped` is among
  them too, though there is something to save.
- The other three, `polynomial`, `waves` and `common_divisors`, have a way that grows more slowly, which
  is told with what must hold for it. They are written down as functions that need all, as that is a
  lot to ask for.
- `scaled`, `written`, `pairs` and `convolution` are no false alarms, as what they write is as much as
  what they read.
- In `selection_sort` and `filtered` Python goes through the data itself and calls a function for each
  element, which is not looked at.
