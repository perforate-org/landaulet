# The signatures next to a threshold

LDoctor (Song and Lu, ICSE 2017) calls work redundant by its share on one input: over half of it, by
default. Here that rule, with the counts that `landaulet` has, stands next to the signatures, which
set how the two counts grow against each other. It is not LDoctor itself, which looks at other
programs and finds the counts by itself. The programs are small and were chosen to tell the two
rules apart, so how many are right says nothing of how many would be elsewhere.

`cargo test -p landaulet-cli --test signatures` measures the programs again and fails if a table is
no longer what comes out. The threshold is applied to the largest input.

## Overlapping subproblems

The programs are in [`subproblems.rs`](../examples/subproblems.rs). The share is 1 − states / calls.
There is something to save where a state was solved more often than once, a result looked up aside,
which the programs count apart from both.

| Program | To save | Share, smallest input | Share, largest input | Threshold | Verdict | Signature |
| --- | --- | --- | --- | --- | --- | --- |
| `fibonacci` | yes | 72.0% | 99.8% | right | overlapping | right |
| `fibonacci_kept` | no | 40.0% | 48.6% | right | bounded | right |
| `fibonacci_thrice` | yes | 80.4% | 82.9% | right | bounded | WRONG: missed |
| `depths` | yes | 59.1% | 87.5% | right | overlapping | right |
| `depths_kept` | no | 43.8% | 49.9% | right | bounded | right |
| `rods` | yes | 68.8% | 98.9% | right | overlapping | right |
| `rods_kept` | no | 75.7% | 96.4% | WRONG: false alarm | overlapping | WRONG: false alarm |
| `rods_forgotten` | yes | 68.2% | 100.0% | right | unclear | unsettled |
| `kept` | no | 21.1% | 41.9% | right | bounded | right |
| `wrong_key` | yes | 61.5% | 99.9% | right | overlapping | right |
| `edits` | yes | 52.6% | 100.0% | right | overlapping | right |
| `edits_kept` | no | 30.8% | 62.4% | WRONG: false alarm | bounded | right |
| `edits_by_depth` | yes | 43.8% | 93.6% | right | overlapping | right |
| `edits_forgotten` | yes | 30.8% | 98.5% | right | unclear | unsettled |
| `chain` | yes | 33.3% | 99.9% | right | overlapping | right |
| `chain_kept` | no | 33.3% | 90.0% | WRONG: false alarm | overlapping | WRONG: false alarm |

- `edits_kept` asks for three states from each. That is two thirds of the calls for good, over the
  threshold, but it does not grow.
- `rods_kept` and `chain_kept` solve each state once, but ask for ever more others from it. Both
  rules take that for solving again. How often a state is *asked for* cannot tell; how often it is
  *solved* can.
- `fibonacci_thrice` does the same three times, whatever the input: growth does not show it.
- `rods_forgotten` and `edits_forgotten` keep only so many results. Their calls follow no formula
  that is known, so nothing is said.

## Pruning headroom

The programs are in [`searches.rs`](../examples/searches.rs). The share is 1 − live / nodes. There is
something to save where a tighter bound or an earlier check lowers the order, by what the code does.
That is closer to what the signature asks than to what the threshold does: of `digits`, three
quarters of the nodes do lead to nothing, but each is left at once.

| Program | To save | Share, smallest input | Share, largest input | Threshold | Verdict | Signature |
| --- | --- | --- | --- | --- | --- | --- |
| `everything` | yes | 83.9% | 100.0% | right | in_vain | right |
| `not_too_much` | yes | 70.6% | 99.9% | right | in_vain | right |
| `could_fit` | no | 44.4% | 48.3% | right | bounded | right |
| `too_much` | yes | 100.0% | 100.0% | right | none_needed | unsettled |
| `digits` | no | 70.6% | 74.3% | WRONG: false alarm | bounded | right |
| `stray` | yes | 66.7% | 93.3% | right | in_vain | right |

- `too_much` has no result at all. That is said, but not that it could be pruned.
