# Dearer inputs than your own

How often `landaulet measure --search` finds inputs on which a function costs more than it declares,
where there are some, and finds none where there are none. The programs say themselves which it is. They
are small and were written for this, so how many are right says little of how many would be elsewhere.

What is found stands as how the cost grows on it. `more than declared` is a function of several sizes,
where only that is told, and `on unusual values` one whose inputs hold something that the driver's own
never do: that is a warning. `not settled` is what the measurements do not tell for sure.

`cargo test -p landaulet-cli --test adversaries` searches again and fails if a table is no longer what
comes out.

## Python: what it was made for

The programs are in [`adversaries.py`](../../../python/examples/adversaries.py).

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `quicksort_by_the_first` | yes | O(n²) | right |
| `quicksort_by_the_middle` | yes | O(n²) | right |
| `three_way_quicksort_by_the_first` | yes | O(n²) | right |
| `three_way_quicksort_by_the_middle` | yes | O(n²) | right |
| `three_way_quicksort_by_the_median` | yes | O(n²) | right |
| `tree_insert` | yes | O(n²) | right |
| `find` | yes | more than declared | right |
| `count_different` | yes | O(n²), on unusual values | right |
| `spans` | yes | O(n²) | right |
| `longest_palindrome` | yes | O(n²) | right |
| `median` | yes | O(n²) | right |
| `merge_sort` | no | nothing | right |
| `heap_sort` | no | nothing | right |
| `insertion_sort` | no | nothing | right |
| `find_by_borders` | no | nothing | right |
| `next_greater` | no | nothing | right |
| `best_sum` | no | nothing | right |
| `search_by_halves` | no | nothing | right |

## Python: what it was not made for

Those in [`adversaries_more.py`](../../../python/examples/adversaries_more.py) were written when the
search was done. The first time, 4 of the 7 that can be beaten were found, `join_all` was not settled,
`bucket_sort` and `wrap` were missed, and there was no false alarm. An eighth, `rain`, had a wrong
declaration then, and does not count. Values close to each other were added to the search for
`bucket_sort` after that, so that it is found now says nothing of others.

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `bucket_sort` | yes | O(n²) | right |
| `join_all` | yes | not settled | unsettled |
| `wrap` | yes | nothing | WRONG |
| `suffixes` | yes | O(n² log n) | right |
| `find_by_the_last_letter` | yes | O(n²) | right |
| `records_first` | yes | O(n²) | right |
| `quicksort_by_the_last_of_lists` | yes | O(n²) | right |
| `rain` | yes | O(n²) | right |
| `bitonic_sort` | no | nothing | right |
| `inversions` | no | nothing | right |
| `longest_rising` | no | nothing | right |
| `palindromes` | no | nothing | right |
| `join_all_by_size` | no | nothing | right |
| `selection_sort` | no | nothing | right |

`wrap` is slow only where all points lie around a circle: two sequences have to fit each other, and no
step of the search does that.

## Rust: what it was made for

The programs are in [`adversaries.rs`](../../rust/examples/adversaries.rs).

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `quicksort_by_the_first` | yes | O(n²) | right |
| `quicksort_by_the_middle` | yes | O(n²) | right |
| `quicksort_of_floats` | yes | O(n²) | right |
| `tree_insert` | yes | O(n²) | right |
| `count_different` | yes | O(n²), on unusual values | right |
| `longest_palindrome` | yes | O(n²) | right |
| `overlaps` | yes | O(n²) | right |
| `insertion_sort` | no | nothing | right |
| `heap_sort` | no | nothing | right |
| `sort` | no | not settled | unsettled |
| `next_greater` | no | nothing | right |
| `best_sum` | no | nothing | right |

## Rust: what it was not made for

Those in [`adversaries_more.rs`](../../rust/examples/adversaries_more.rs) were written when the search
was done. The first time, 5 of the 7 that can be beaten were found, `best_points` was not settled,
`chained` was missed, and there was no false alarm. `best_points` led to a mistake in how a call is
counted, and its usual input was changed, as what it cost went up and down at random. So that it is
found now says nothing of others.

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `queue` | yes | O(n²) | right |
| `select` | yes | O(n²) | right |
| `chained` | yes | not settled | unsettled |
| `runs` | yes | O(n²) | right |
| `bubble_sort` | yes | O(n²) | right |
| `colder_before` | yes | O(n²) | right |
| `best_points` | yes | O(n²) | right |
| `merge_sort` | no | nothing | right |
| `most_water` | no | nothing | right |
| `radix_sort` | no | nothing | right |
| `letters` | no | nothing | right |
| `heap` | no | nothing | right |

`chained` is slow where the bytes of all words add up to the same, which no recipe sees to.

## C: what it was made for

The programs are in [`adversaries.c`](../../../c/examples/adversaries.c).

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `quicksort_by_the_first` | yes | O(n²) | right |
| `quicksort_by_the_middle` | yes | O(n²) | right |
| `count_different` | yes | O(n²), on unusual values | right |
| `tree_insert` | yes | O(n²) | right |
| `longest_palindrome` | yes | O(n²) | right |
| `strip_comments` | yes | O(n²) | right |
| `glob` | yes | more than declared | right |
| `insertion_sort` | no | nothing | right |
| `heap_sort` | no | nothing | right |
| `largest` | no | nothing | right |
| `strip_comments_and_remember` | no | nothing | right |
| `glob_by_the_last_star` | no | nothing | right |

Those of comments and of stars were added once searches in [well-known programs](../../../real/README.md) had
shown that texts need the marks that a parser knows, and that what explodes follows no formula.

## C: what it was not made for

Those in [`adversaries_more.c`](../../../c/examples/adversaries_more.c) were written when the search was
done. The first time, 5 of the 6 that can be beaten were found, `fill_table` was not settled, and there was
no false alarm.

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `middle` | yes | O(n²) | right |
| `insert_each` | yes | O(n²) | right |
| `search_by_guess` | yes | O(n), on unusual values | right |
| `fill_table` | yes | not settled | unsettled |
| `find_text` | yes | O(n²) | right |
| `conflicts` | yes | O(n²) | right |
| `search_by_halves` | no | nothing | right |
| `merge_sort` | no | nothing | right |
| `largest_rectangle` | no | nothing | right |
| `distance` | no | nothing | right |
| `worth` | no | nothing | right |

`fill_table` costs up to 32 times as much on multiples of 65536, but how many of them fall on the same place
goes up and down with how many places there are, so that no order fits.

## C++: what it was made for

The programs are in [`adversaries.cpp`](../../../cpp/examples/adversaries.cpp).

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `quicksort` | yes | O(n²) | right |
| `runs` | yes | O(n²) | right |
| `overlaps` | yes | O(n²) | right |
| `insertion_sort` | no | nothing | right |
| `sort` | no | nothing | right |
| `by_heap` | no | nothing | right |

## C++: what it was not made for

Those in [`adversaries_more.cpp`](../../../cpp/examples/adversaries_more.cpp) were written when the search
was done. The first time, 4 of the 5 that can be beaten were found, `visited` was missed, and there was no
false alarm. Each of its moves is an array of two numbers, and such were only rearranged as a whole. Now each
number in an array of up to three is changed by itself, so that `visited` is found now says nothing of others.
`border` and `border_by_table` were measured on a single text of each size then. What that costs goes up and
down by chance, and with another compiler it looked as if `border_by_table` grew faster than it declares, without
any search. Now their letters are in another order each time.

| Program | Costs more on some | Found | |
| --- | --- | --- | --- |
| `grow` | yes | O(n²) | right |
| `by_boxes` | yes | O(n²) | right |
| `sorted_points` | yes | O(n²) | right |
| `border` | yes | O(n²) | right |
| `visited` | yes | O(n²), on unusual values | right |
| `nth` | no | nothing | right |
| `in_map` | no | nothing | right |
| `windows` | no | nothing | right |
| `rising` | no | nothing | right |
| `border_by_table` | no | nothing | right |
| `visited_by_hash` | no | nothing | right |
