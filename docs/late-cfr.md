# Which update should teach the button and blinds?

**Keep linear CFR in batches of 1,024 deals.** Five other ways to update
the strategy gave a player more room to improve on the same deals.
Bigger batches made training faster, but changed which hands qualified
for practice. On the built-in deals, two faster schedules selected 42o
at a decision where a longer run later preferred another move by 0.188 bb.

This concerns [Button & blinds](button-and-blinds.md). Three seats choose
moves, similar flops share a strategy and the turn and river check through.
For a heads-up game with a measured equilibrium gap, start with the
[separate heads-up comparison](cfr-research.md).

## What the comparison measures

Train all three seats, then freeze their average strategies. Give each
seat a chance to improve alone against the other two. Fit that response
on the next deals, then score both plays on the same fresh deals.
An improvement of 0.03 big blinds (bb) per hand would be 3 bb per
100 hands in this restricted game against these fixed opponents.

A weak response can miss an improvement. Even the sign of a small
change can depend on the scoring deals. Neither the largest gain nor
the mean below is an equilibrium bound. A score error covers only the
last paired comparison, conditional on the trained and fitted strategies.

[All 136 comparisons](late-cfr.csv) include signed baseline, response,
difference and standard error for the button, small blind and big blind,
in that order. For the two summaries only, replace negative differences
with zero. Take the largest (`worst`) and the average (`mean`) of the
three. Tables give medians over seeds. Time excludes the initial warmup.

## Six rules on the same deals

Each of six seeds gives each rule 1,024 batches of 1,024 training deals,
2,097,152 response fitting deals and 262,144 scoring deals. Each rule
takes a turn running first. The largest gain and the mean gain were both
lower for Linear than for each alternative on **all six seeds**.

| Rust rule | Largest gain (bb) | Mean gain (bb) | Train (s) |
| --- | ---: | ---: | ---: |
| Linear | 0.03425 | 0.02813 | 0.976 |
| Classic | 0.05376 | 0.04034 | 0.975 |
| Discount | 0.11342 | 0.08750 | 1.081 |
| DiscountPlus | 0.11388 | 0.08962 | 1.137 |
| Plus | 0.12975 | 0.10215 | 1.039 |
| LinearPlus | 0.19933 | 0.16625 | 1.040 |

In the [trainer](../src/table/late/train.rs), all moves on each deal see
one frozen profile. Regret uses the other players’ reach. The average
uses the acting player’s own reach, including batches when that hand was
absent. All seats update together. The [rules](../src/table/late/train/rule.rs)
differ in what they do with the batch mean regret and the strategy.

- **Classic** gives equal weight to every batch. **Linear** weights both
  regret and strategy by the batch number, starting at one.
- **Plus** uses equal regret weights and a linear average. **LinearPlus**
  weights both linearly. Both clip negative cumulative regret to zero
  after the whole batch. There is no delay or alternating seat update.
- **Discount** scales old positive regrets by `n^1.5 / (1 + n^1.5)`
  and old negative regrets by half before adding the new regret, where
  `n` counts completed batches. Its strategy weights are quadratic.
  **DiscountPlus** uses the same positive discount, clips after adding
  the batch and weights strategies by the fourth power of the batch number.

[Brown and Sandholm](https://arxiv.org/abs/1809.04040) found that the
benefit of clipping in full traversal need not carry over to sampling.
Their sampling procedure differs from this one. The discount parameters
come from [Xu and colleagues, Table 1 and §5.2](https://arxiv.org/html/2404.13891v2).
This comparison isolates updates, leaving the card stream unchanged.
[Li, Chen and Huang](https://arxiv.org/abs/2607.27035) instead spread
chance outcomes over repeated visits. [Guo and Ye](https://arxiv.org/abs/2608.14761)
explain why covering every outcome over time can still give biased feedback
as the learner changes. A different sampler needs its own validation.

## Faster batches

With eight fresh seeds, keep the 1,048,576 training deals and change how
often play updates. The largest gain rose on five of eight seeds for
4,096 deals and three of eight for 8,192. Compare within each seed before
taking the median. The difference of two medians can have a different sign.

| Deals per batch | 64 | 128 | 256 | 512 | 1,024 | 2,048 | 4,096 | 8,192 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Train (s) | 1.779 | 1.509 | 1.298 | 1.125 | 0.980 | 0.843 | 0.747 | 0.686 |
| Largest gain (bb) | .03538 | .03660 | .03601 | .03516 | .03445 | .03682 | .03416 | .03508 |

For the two fastest sizes, check again with **12 new seeds** starting
at deal 10,000,000. Fit on 8,388,608 deals and score 1,048,576. The
1,024-deal reference now has a median largest gain of 0.04185 bb. The
next table shows paired changes from that reference. Positive changes
mean more room for the fitted response.

| Batch | Training time saved | Largest gain change (bb) | Resampled middle 95% | Seeds higher | Mean gain change (bb) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 4,096 | 23.7% | +0.00029 | −0.00088 to +0.00118 | 6/12 | +0.00036 |
| 8,192 | 29.8% | +0.00089 | +0.00036 to +0.00241 | 10/12 | +0.00063 |

The ranges use 50,000 resamples of 12 paired seeds with replacement
(Python `random.Random(657481)`, sample in file order with `randrange`,
sorted median positions 1,250 and 48,750 counting from one).
Both sizes passed the preliminary screen of 20% time saved and upper
endpoints below a 10% increase in either summary. The median changes
remain small, and twelve pairs leave considerable uncertainty.

## Would practice teach the same hands?

Use [two training and pricing runs](button-and-blinds.md#reproduce-the-preset-in-rust)
for each size. Starting at deal 5,505,024, train one more profile on
4,194,304 deals in batches of 1,024 and price it on the next 2,097,152.
Check each qualifying move against that profile. A reversal means a
different move priced higher by over 0.0000000001 bb. The profiles and
pricing samples both changed, so a reversal alone cannot identify an error.

[Practice data](late-practice.csv) for the 16 reserved seeds, excluding
the classroom seed, give the totals below. Count a hand once per seed,
decision and starting class. Times are median seconds for two profiles.

| Batch | Training | Pricing | Eligible | Same as 1,024 | Reversals |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1,024 | 1.951 | 0.501 | 6,301 | 6,301 | 1 |
| 4,096 | 1.492 | 0.500 | 6,275 | 5,716 | 2 |
| 8,192 | 1.365 | 0.497 | 6,369 | 5,723 | 1 |

Shared exercises always agreed on the move. All selected cases had at
least 100 effective follow-up deals, without an untrained earlier action
or actor. Larger batches still dropped about 9% of the reference cases.
On seed 42 separately, 390, 379 and 395 decisions qualified respectively,
with zero, one and two reversals. Here is every reversal across both sets.

| Seed | Batch | Public node | Class | Higher by (bb) |
| --- | ---: | ---: | --- | ---: |
| 5271311 | 4,096 | 0 | J8s | 0.00851 |
| 820019 | 1,024 | 6 | T2o | 0.11913 |
| 910847 | 4,096 | 0 | Q6s | 0.01304 |
| 910847 | 8,192 | 13 | T9s | 0.26509 |
| 42 | 4,096 and 8,192 | 6 | 42o | 0.18839 |
| 42 | 8,192 | 4 | KJs | 0.01234 |

## Does more even coverage help?

**Keep the original random deals.** A pilot made rare hands appear much
more regularly in a training batch. On new deals there was no clear
improvement in the trained strategies.

[Li, Chen and Huang](https://arxiv.org/abs/2607.27035) spread chance
outcomes across repeated visits to the same node.
[Guo and Ye](https://arxiv.org/abs/2608.14761) study how the order
of public outcomes affects learning. Here we tried a different idea
for *private* cards. We reset the schedule every time the strategy
changes. Neither paper establishes how well this experiment should
work in a three-player game.

For each of the last three seats we spread the offers across all
1,326 card pairs in starting-hand order. Each seat gets a fresh
random offset per batch. We shuffle the order between seats. If an
offer hits a card already used, we redraw the entire pair uniformly
from the remaining deck. Each free pair has the same chance on a
single deal with these unrestricted ranges. Deals within a batch are
correlated. This procedure needs a separate analysis for weighted ranges.

In the pilot we checked 3,115,008 combinations of seat, training batch
and hand class. Ordinary deals missed the class entirely in **67,501**
cases. Balanced offers missed it in **1,152**.

On 16 unused seeds we trained each rule on 1,048,576 deals. We fitted
the responses on 8,388,608 more and scored them on another 1,048,576.
Both later stages used ordinary deals. A lower gain means the fitted
opponent found less room to improve.

| Change from ordinary deals (bb) | Median paired change | 95% resampling interval |
| --- | ---: | ---: |
| Largest gain | +0.001146 | −0.002081 to +0.003464 |
| Mean gain | −0.000043 | −0.001330 to +0.001409 |

The largest gain fell on seven seeds and rose on nine. Both intervals
include zero. We lacked evidence for a change. A stronger response
could still find a bigger gain.

The [Rust study and raw results](https://github.com/wth-lg/WSolver/releases/download/v0.70.0/WSolver-0.70.0-chance-study.tar.gz)
include the patch, seeds, baseline commit and resampling recipe.
The upper endpoint for mean gain is +0.0014094964. The original
archive displayed +0.001410 after rounding twice. This table rounds
once from the raw values.
Use a separate checkout of [0.70.0](https://github.com/wth-lg/WSolver/tree/v0.70.0)
to repeat the experiment.

## Rerun on a Mac

The original measurements used an M3 Max, four workers, macOS 27.3,
Rust 1.99.1 and an optimized build. The two CSV files keep those times.
A [later parallel update](speed.md#button-and-blinds-training) preserved
the default profile and reduced training time. Current timings and byte
counts can therefore differ from the original study.
`bytes` estimates peak trainer buffers and stacks, excluding allocator
and runtime overhead. Under the original layout the linear runs used
26.7, 34.8 and 45.5 MiB for 1,024, 4,096 and 8,192 deals respectively.

Run the [method comparison](../examples/late_cfr.rs) or
[practice check](../examples/late_practice.rs) from the source directory.
Omit the argument for just the classroom seed. Individual ranking changes
print separately from the CSV with zero-based node and class numbers.

```sh
cargo run --release --locked --example late_cfr -- screen
cargo run --release --locked --example late_cfr -- sizes
cargo run --release --locked --example late_cfr -- sensitive
cargo run --release --locked --example late_practice -- all
```

The [first implementation with all six rules](https://github.com/wth-lg/WSolver/commit/93cc53a5183ab456f80588b5d564c7bc84469579)
matched the original linear profile bit for bit on three schedules.
A separate recursive traversal accumulated every hand’s own reach on
each batch. Across 18 small comparisons the largest absolute probability
difference was below 1.01 × 10⁻¹³ using the same regret arithmetic order.
That order matters. Scaling after summing instead of before can turn a
mathematical tie into a tiny positive regret and change a later action.
Compare identical builds and deals before relying on a difference.
