# The signatures next to a threshold

LDoctor (Song and Lu, ICSE 2017) calls work redundant by its share on one input: over half of it, by
default. Here that rule, with the counts that `landaulet` has, stands next to the signatures, which
set how the two counts grow against each other. It is not LDoctor itself, which looks at other
programs and finds the counts by itself. The programs are small and were chosen to tell the two
rules apart, so how many are right says nothing of how many would be elsewhere.

`cargo test -p landaulet-cli --test signatures` measures the programs again and fails if a table is
no longer what comes out. The threshold is applied to the largest input.

## Overlapping subproblems

The programs are in [`subproblems.rs`](../examples/subproblems.rs). There is something to save where a
state was solved more often than once, a result looked up aside, which the programs count for
themselves. The share is 1 − states / calls, as LDoctor would have it, and 1 − states / solved, with
the calls left out that only looked a result up. The signature sets `solved` against `states`.

| Program | To save | Share by `calls` | Threshold | Share by `solved` | Threshold | Verdict | Signature |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `fibonacci` | yes | 99.8% | right | 99.8% | right | overlapping | right |
| `fibonacci_kept` | no | 48.6% | right | 1.7% | right | bounded | right |
| `fibonacci_thrice` | yes | 82.9% | right | 67.4% | right | bounded | WRONG: missed |
| `depths` | yes | 87.5% | right | 87.5% | right | overlapping | right |
| `depths_kept` | no | 49.9% | right | 0.4% | right | bounded | right |
| `rods` | yes | 98.9% | right | 98.9% | right | overlapping | right |
| `rods_kept` | no | 96.4% | WRONG: false alarm | 49.1% | right | bounded | right |
| `rods_forgotten` | yes | 100.0% | right | 99.9% | right | unclear | unsettled |
| `kept` | no | 41.9% | right | 0.0% | right | bounded | right |
| `wrong_key` | yes | 99.9% | right | 99.9% | right | overlapping | right |
| `edits` | yes | 100.0% | right | 100.0% | right | overlapping | right |
| `edits_kept` | no | 62.4% | WRONG: false alarm | 9.4% | right | bounded | right |
| `edits_by_depth` | yes | 93.6% | right | 85.7% | right | overlapping | right |
| `edits_forgotten` | yes | 98.5% | right | 97.9% | right | unclear | unsettled |
| `chain` | yes | 99.9% | right | 99.9% | right | overlapping | right |
| `chain_kept` | no | 90.0% | WRONG: false alarm | 69.8% | WRONG: false alarm | bounded | right |

- `edits_kept`, `rods_kept` and `chain_kept` solve each state once, but ask for more than one from each,
  the last two for ever more. By `calls` that looks like solving them again.
- A state that asks for no other, as a rod of length 0, tells nothing of whether it was looked up. It
  counts as solved each time, which is why `chain_kept` is still over the threshold. It does not grow.
- `fibonacci_thrice` does the same three times, whatever the input: growth does not show it, and a
  threshold does.
- `rods_forgotten` and `edits_forgotten` keep only so many results. How often they solve a state
  follows no formula that is known, so nothing is said.

## Pruning headroom

The programs are in [`searches.rs`](../examples/searches.rs). The share is 1 − live / nodes. There is
something to save where a tighter bound or an earlier check lowers the order, by what the code does.
That is closer to what the signature asks than to what the threshold does: of `digits`, three
quarters of the nodes do lead to nothing, but each is left at once.

| Program | To save | Share by `nodes` | Threshold | Verdict | Signature |
| --- | --- | --- | --- | --- | --- |
| `everything` | yes | 100.0% | right | in_vain | right |
| `not_too_much` | yes | 99.9% | right | in_vain | right |
| `could_fit` | no | 48.3% | right | bounded | right |
| `too_much` | yes | 100.0% | right | none_needed | unsettled |
| `digits` | no | 74.3% | WRONG: false alarm | bounded | right |
| `stray` | yes | 93.3% | right | in_vain | right |

- `too_much` has no result at all. That is said, but not that it could be pruned.
