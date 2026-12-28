# When does Stock finish sooner on a Mac?

## What changes for you

On one M3 Max, a showdown prototype saved **9.5%** of the time to reach
the same accuracy target on `As 7d 2c` and **1.9%** on `As Ts 5s`.
Compact now chooses the calculation automatically. Keep your usual settings.

In the three-player Rust library, four workers cut median time on two
small turns. Some runs took longer than the serial solve. One worker
remains the default.

## Heads-up showdowns

**A** was Stock at `b1394d38255b`. **B** added the prototype to that revision.
Each timing shows median seconds A → B and the median of the paired
**B/A** ratios. Below 1 means less time.

| Board | 20 rounds | First [gap](cfr-research.md#what-a-small-gap-tells-you) ≤ 0.1% | Target round |
| --- | ---: | ---: | ---: |
| As 7d 2c | 2.779 → 2.619 (0.948) | 16.840 → 15.324 (0.905) | 120 |
| As Ts 5s | 1.916 → 1.937 (1.003) | 15.859 → 15.182 (0.981) | 150 |
| 2c 7d 9h 5h | 0.0859 → 0.0806 (0.925) | 0.476 → 0.402 (0.912) | 110 |
| As 7d 2c 4h Qh | 0.00547 → 0.00537 (0.990) | 0.00932 → 0.00906 (0.972) | 70 |
| Ac Ad Th | — | 17.935 → 15.790 (0.943) | 160 |
| As Js 3h | — | 18.911 → 18.593 (0.984) | 180 |

Each of the first four boards had one discarded warm-up pair per stopping
rule, then six alternating AB/BA pairs. The last two flops had four balanced
pairs each, without warm-up. All outliers count.

At 20 rounds the monotone flop took 0.3% longer by paired median. On
`As 7d 2c` individual ratios ranged from 0.89 to 1.52, and one turn
pair reached 7.23. To target on `As 7d 2c`, the median ratio was 0.843
with A first and 0.907 with B first.

### Why the board matters

The [solver](../src/equity/sweep.rs) measures the span of positive opponent
weights by subtracting their smallest `f32` exponent field from the largest.
Up to 18 steps, one band lets `f64` sum all 1,326 possible weights exactly.
At 19–37 steps, [two bands](../src/equity/sweep/pair.rs) share one walk
through the ranks. Each tracks blocked cards separately and adds back
the identical hand once because both cards exclude it. Win, tie and loss
payments still combine high band first, low second, with one final cast.
This changes no bets, round weights or seat order.

Folds keep their own path. Above 37 steps the solver makes separate passes,
using smaller buffers if neither range exceeds 128 hands. The two-band
path needs no new heap allocation. Median paired peak footprint changed
by less than 0.01% on both main flops under both stopping rules.

Separate counts over 20 rounds show how often the change applied.
Of showdown calls with positive reach, 85.3% qualified on `As 7d 2c`
and 2.0% on `As Ts 5s`.

### What matched after integration

On all eight main and control runs, #448 (`0403faf`) matched A's strategy
and action values byte for byte, plus its checkpoints, memory estimates and
stops. Matching bits checks consistency. The gap measures the incentive
to change strategy.

One larger unpaired test used `2c 7d 9h`, pot 5 bb, 97.5 bb behind and
33% or 75% on every street. The prototype and #448 matched the reference
across 7,056 hand rows and 16,464 action values at round 150 (0.09030%).
The #448 run took 108.24 seconds after planning, with a peak footprint
of 7,816,402,752 bytes and zero swaps. This single run establishes no speedup.

## Three-player turns

**A** used the serial trainer at `0b1d5c582385`. **B** used the trainer
merged in #445 (`e088dde`). Times are medians. Speedup is median paired
**A/B**, shown overall and by launch order.

| Hands per seat | Rounds | B workers | A → B (ms) | Speedup | A first / B first | B faster |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 7 / 7 / 7 | 32 | 4 | 294.08 → 102.07 | 2.84× | 2.70× / 2.84× | 10/12 |
| 4 / 4 / 4 | 128 | 4 | 238.53 → 90.35 | 2.64× | 2.64× / 2.63× | 11/12 |
| 2 / 3 / 1 | 32 | 1 | 7.26 → 6.72 | 1.08× | 1.08× / 1.08× | 12/12 |

Four workers took 777 and 612 ms on two seven-hand runs and 451 ms
on one four-hand run. The serial control stayed within its 5% slowdown
limit. All three comparisons include a change in memory layout.

The [trainer](../src/three/value/train.rs) freezes play for one seat at a
time. [Workers](../src/three/value/parallel.rs) update disjoint blocks of
regrets and strategy sums grouped by private hand. They keep river order,
join and sum results in hand order. Each seat installs its new policy
before the next seat starts. After the final round the trainer measures
each seat's best response against the other two average strategies.
**A three-player average has no equilibrium certificate.**

Request one to four workers. The widest range caps the pool, and each
seat uses at most one worker per hand. A single worker needs no pool.
Parallel training budgets 2 MiB of stack per worker plus scratch and
indexed results. For seven hands the estimate rose from 1,196,848 to
9,613,792 bytes. Actual process footprint can differ.

Check the quote before adding hands. With this menu the limit of 512 million
work units rules out eight hands per seat at 32 rounds and five at 128.

Across seven test games, one through four workers matched serial policy
rows, root values, responses and sampled action prices bit for bit.

## Repeat the comparisons

Use `cargo build --release --locked --lib` and a release Rust driver.
The shared Mac had 16 CPU cores and 64 GiB of memory. Launch builds
one at a time in fresh processes. Parse inputs with `wsolver::from_json`
before starting `Instant`. Exclude startup, export and independent checks.

### Compact inputs

To test the merged change, compare #448 with its parent. Adapt the
[Compact example](../examples/compact_study.rs) and time from `Tree::new` through
`solve_compact(Schedule::Stock, Mode::Physical, &cancel, callback)`.
Collect progress in memory. Include both responses and the final report.

Use the [range recipes](cfr-screen.md#rebuild-the-inputs) at `0403faf`.
Pot and stack behind are in bb. Both seats use the listed percentages
of the pot, starting on the board shown.

| Board | Recipe | Hands each | Pot / stack | Bets by street |
| --- | --- | ---: | ---: | --- |
| As 7d 2c | Saved raised flop | 1,176 | 5 / 17.5 | 50 / 50 / 75 |
| As Ts 5s | Range 4 | 1,176 | 14 / 63 | 33 / 50 / 100 |
| 2c 7d 9h 5h | Sampled turn | 1,128 | 5 / 97.5 | 33 or 75 / 50 or 100 |
| As 7d 2c 4h Qh | Saved raised river | 1,081 | 20 / 10 | 75 |
| Ac Ad Th | Range 2 | 1,176 | 11 / 51 | 66 / 75 / 75 |
| As Js 3h | Range 2 | 1,176 | 9 / 36 | 33 / 75 / 75 |

Use `f32`, no suit sharing, rake, locks or raises, and no extra shove.
Set the all-in threshold to 0.95. Use 16 threads (one for the river
control), 2,048 MiB and 60 seconds. Set the target to zero for 20
rounds. For 0.1% allow 500 rounds, or 300 on the last two holdout flops.

For the large flop keep the sampled ranges before removing 5h (1,176
hands each). Allow 240 seconds and 500 rounds at 0.1%. Call
[`plan_wide_stock`](../src/postflop/train/wide.rs) on the tree and time
`run(7454, &cancel, callback)` with a separate 7,454 MiB allowance.

### Three-player inputs

Use `Qs 8s 4d 2c`, pot 10, stacks `[35,20,50]`, 50% on turn and river,
no raises or extra shove. Take the indicated number of hands from the
start of each seat's line. The control uses stacks `[11,2,11]` and a 100% river bet.

```text
KsJs,KhKd:0.25,AhTh,9c9d,7h6h,5c5s,JhTh
8c8d,JsTs,AsTs,QdJd,AcKc,Ad6d,4h4c
AcAd,QhQc,Th9h,3s3d,JcJd,6c5c,AhKs
```

Follow the [three-seat example](../src/three.rs) with `max_iterations` 1
and target zero. Pass the table's rounds explicitly. Time `Game::new`,
`quote`, `training_quote(rounds)` and `train(rounds, Schedule::Stock, &cancel, callback)`
through the fresh measurement. For B use `training_quote_with_workers(rounds, workers)`
and `train_with_workers(rounds, Schedule::Stock, workers, &cancel, callback)`.
Rotate the games, discard one warm-up pair per game and keep 12 alternating
pairs. Use one solve per launch except for the control, which uses the
median of 11 solves per launch.
