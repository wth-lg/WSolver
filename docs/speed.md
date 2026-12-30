# How fast are the local solvers on a Mac?

## What changes for you

On one M3 Max, a showdown prototype saved **9.5%** of the time to reach
the same accuracy target on `As 7d 2c` and **1.9%** on `As Ts 5s`.
Compact now chooses the calculation automatically. Keep your usual settings.
A [later change to river prices](#one-pass-for-river-folds-and-calls)
saved about 5% on two different flops using 0.41.0 as the reference.

In the three-player Rust library, four workers cut median time on two
small turns. Some runs took longer than the serial solve. One worker
remains the default.

For [Button & blinds](#button-and-blinds-training), the same four workers
now train a profile in about 0.4 seconds on this machine.

For a [four-card Omaha river call](#four-card-omaha-call-charts), a
change of bet reuses the hands. With both ranges full, a scan at the
new price takes about 0.14 ms for all callers once the chart is ready.

## What changes in an Omaha solve?

In the [two-bet lesson](local-tools.md#why-two-prices-are-enough-here),
alternating Stock reached the 0.001% goal in **1,504 rounds** on both builds.
Training took about **1.58 ms** on the newer build on this M3 Max, down from
**1.72 ms**. This times one prepared game. Comparing 16 menus also involves
making those games, solving each one and displaying the answers.

Two changes save work in the local, heads-up Omaha trainer.

1. [Keep the first player's current strategy](https://github.com/wth-lg/WSolver/pull/675).
   OOP acts first in the betting round. In alternating training, IP sees
   OOP's updated strategy before making its own update. Only IP has changed
   since then. Refresh IP alone at the start of the next round. An accuracy
   check replaces both strategies with averages, so rebuild **both** from
   regrets before resuming. Simultaneous updates still refresh both.
2. [Price the last move directly](https://github.com/wth-lg/WSolver/pull/676).
   When the opponent's move ends the hand, use each deal's probability
   as soon as it's multiplied by the move's frequency. This saves one write
   and one read per deal. Keep the existing scratch space for moves with
   later decisions. This applies to both update orders.

### Timings for nine games

[All 48 comparisons](omaha-sweep.csv) include each game's node, deal and
action counts, worker budget, solve limit and final gap. The gap is the
mean chip gain available from switching to a best reply, as a percentage
of the starting pot. A missed goal means the trainer used its full round
limit. The two builds agreed on every gap, stop reason and round count.

| Game | Order | Workers | Result | Before (ms) | After (ms) | Paired time change |
| --- | --- | ---: | --- | ---: | ---: | ---: |
| menu | Alternating | 1 | 0.001% goal in 1,504 rounds | 1.72 | 1.58 | −8.1% |
| menu | Simultaneous | 1 | 0.001% missed at 32,768 | 36.40 | 33.46 | −7.9% |
| raise | Alternating | 1 | 2,048 fixed rounds | 15.85 | 14.46 | −9.0% |
| shallow | Alternating | 1 | 0.01% goal in 1,408 | 3.98 | 3.70 | −6.9% |
| both | Alternating | 2 | 0.1% goal in 128 | 24.21 | 22.12 | −8.5% |
| both | Simultaneous | 2 | 0.1% missed at 768 | 101.64 | 92.79 | −8.9% |
| flop | Simultaneous | 2 | 0.5% goal in 64 | 24.46 | 25.06 | +2.3% |

Across 576 pairs, the newer build was faster in **503**. The median
paired ratio favored it in 43 of 48 rows. Taking the median of those
48 ratios gives **4.6% less time**. The two new cases, `shallow` and
`deep`, were added after the changes. Eleven of their 12 rows improved.
All five slower rows used simultaneous updates. The two-worker flop
took longer in all 12 pairs at both the fixed horizon and the gap goal.

The update order affected accuracy more than these small timing differences.
Alternating reached 12 of 12 goals and simultaneous reached 3 of 12.
These counts include repeat games at different worker counts. For
`both`, two workers finished **192** simultaneous rounds in 22.74 ms
versus 32.57 ms for alternating. Yet only alternating cleared the
0.1% goal within 768 rounds. In alternating mode the seat updates run
one after the other. Two workers can still share the best-reply checks.
Check the gap in your own game before choosing.

### Repeat the comparison

Run the [example](../examples/omaha_sweep.rs) in release mode. The final
argument is the number of timed solves per row. Use 1 to 100. Run without
the argument for one timed solve.

```sh
cargo run --locked --release --example omaha_sweep -- 3 > sweep.csv
```

To reproduce the pair, build the same example on [0.52.0](https://github.com/wth-lg/WSolver/tree/ddbfd56d2f768c2399b07ef45587e1b64482eff7)
and [the updated solver](https://github.com/wth-lg/WSolver/tree/3e49bbd23c28711097e82ad388ab68eab1ba6811).
Copy `examples/omaha_sweep.rs` into both source trees first. This run
used rustc 1.99.1 for arm64 with the locked dependencies and default
release flags. Each process ran all 48 rows. Alternate which binary runs
first, discard one pair of processes and keep 12 more pairs.

- The clock starts after one warmup solve per row supplies its deterministic
  gap and stop. `mean_ns` averages three fresh solves including the worker
  pool, training, scheduled best replies and dropping the results. It
  excludes game preparation, the work estimate and printing.
- `before_ns` and `after_ns` in the comparison file are separate medians.
  `paired_time_ratio` is the median of the 12 ratios of new time to old
  time. A value below 1 means less time. Each row has equal weight.
- Blank `goal_pct` runs the stated number of rounds. The goal rows allow
  four times as many, checking every 32 rounds and at the end. The `bytes`
  and `work` columns are the unchanged budget estimates at the full
  horizon. Earlier stops use less work. This experiment measures only
  Stock on these small Omaha chip games.

## One pass for two or three choices

On 8♠ 8♥ 3♣ J♦, DCFR+ reached the 0.01% target in 250 rounds with
both builds. The new build saved about **2 ms** on this four-worker run.
On other boards the difference can be much smaller or go the other way.

When a hand faces two or three choices, [Compact](https://github.com/wth-lg/WSolver/pull/656)
now uses the weighted hand value immediately to update the regrets and
strategy totals. This saves a second read of the action values and policy.
The order of the arithmetic is unchanged. Stock, both HS schedules, DCFR,
DCFR+ and CFR+ use this loop. Predictive methods and WOP-CFR have their
own updates. Larger menus still mix all choices before updating.

| Case | Board | Method | Stop | Before (ms) | After (ms) | Paired change |
| --- | --- | --- | --- | ---: | ---: | ---: |
| hT1 | 5d 6h 8d 9s | Stock | 240 rounds | 53.26 | 50.00 | −6.25% |
| hF1 | Ac 8h 3d | Stock | 100 rounds | 190.55 | 182.37 | −4.20% |
| cT1 | Qs 9h 4d 2c | Stock | 0.01% | 122.72 | 125.61 | +0.53% |
| hT6 | 8s 8h 3c Jd | DCFR+ | 0.01% | 40.44 | 38.43 | −3.98% |
| hF4 | 5s 5h Ks | Stock | 0.1% | 1204.92 | 1190.52 | −1.27% |
| cR3 | 6h 5h 4h 3h 2h | HS-30 | 0.05% | 0.273 | 0.280 | +3.75% |

[All 30 cases](hand-updates.csv) include **420 paired runs**. The change
was faster in 301 pairs. The median paired time ratio favored the new
build in 21 cases. All 20 positive targets were met.
Ten fixed budgets ran to their caps. Each build reported the same
strategies, values, gaps and stopping rounds as the other.

The time columns are separate medians of the solver's `seconds`.
For the paired change, divide after by before within each pair, take
the median ratio for that case, subtract one and multiply by 100. The
median of all 30 case ratios was 0.994. The last nine cases, starting
at hT2, were held out of the pilot. Seven improved. Their median ratio
was 0.996. The CSV also includes whole-process instruction and cycle
ratios from `/usr/bin/time -lp`. On cT1 fewer instructions still took
longer. Sub-millisecond differences are especially sensitive to timing
noise.

[Li and Huang, Table 16](https://arxiv.org/html/2609.11923v1#S14.T16)
tested combining work on an NVIDIA A100. That prompted a separate test
of the CPU loops here. One early version lost vector instructions.
Choosing between signed and clipped regret outside the loop restored
them on this Mac.

### Repeat the hand update comparison

Build [0.50.0](https://github.com/wth-lg/WSolver/tree/v0.50.0) and
[the change](https://github.com/wth-lg/WSolver/tree/a50af9c038b7ef5786db3a619b2cae2374824974) with
`cargo build --release --locked`. Use the public archive and extra
menus in the [opponent comparison](#repeat-the-comparison). For each
row set `threads`, `isomorphism`, `max_iterations`, `max_seconds`
and `target_exploitability` (the CSV's `target_percent`).
For example, pipe this request to each build.

```sh
unzip -p "$HOME/Downloads/CFR-Mac-20261227.zip" cases.json |
  jq -c '.hT6 | .threads = 4 | .isomorphism = true | .max_seconds = 45' |
  target/release/wsolver solve-compact - dcfr-plus |
  jq '{seconds, iterations, exploitability_pct, stopped}'
```

We used an M3 Max, macOS 27.3 and Rust 1.99.1. Alternate which build
runs first. Discard two warmup pairs. Use 18 measured pairs per fixed
budget and 12 per positive target. The earlier comparison below used
different builds.

## One less array pass at an opponent decision

The chance of an opposing action already scales the weight carried down
its branch. [Compact](https://github.com/wth-lg/WSolver/pull/621) now
writes the first result directly into the output, then adds the others
in order. This saves one clear and one addition across the array.

On Q♠ 9♥ 4♦ 2♣ Stock hit the 0.01% target at round 450 on both builds.
We saved **5.6 ms** on this M3 Max. The low flop took slightly longer.

| Board | Stop | Before (ms) | After (ms) | Paired change |
| --- | --- | ---: | ---: | ---: |
| Qs 9h 4d 2c | 0.01% target | 138.36 | 132.76 | −4.4% |
| Ac 8h 3d | 100 rounds | 198.01 | 191.39 | −3.7% |
| 4c 3h 2s | 100 rounds | 131.62 | 132.60 | +0.7% |

[All 21 cases](opponent-actions.csv) summarize 312 measured pairs. Times
are separate medians of the `seconds` field in `solve-compact`. For the paired
change we divided after by before in each pair, then took the median.
Small differences can come from machine load. The median of the 21
per-case ratios was 0.987. All ten fixed budgets ran to their caps.
All eleven positive targets were met. Apart from time, the reports matched.

### Repeat the comparison

Build [0.48.0](https://github.com/wth-lg/WSolver/tree/v0.48.0) and
[the change](https://github.com/wth-lg/WSolver/tree/8051c5549e9ab03c333f81d572eb88144cd69006)
with `cargo build --release --locked`. We used Rust 1.99.1 on macOS 27.3.
Try the [public cases](https://github.com/wth-lg/WSolver/releases/download/v0.17.0/CFR-Mac-20261227.zip)
with both binaries.

```sh
unzip -p "$HOME/Downloads/CFR-Mac-20261227.zip" cases.json |
  jq -c '.cT1 | .isomorphism = false | .max_seconds = 45' |
  target/release/wsolver solve-compact - stock |
  jq '{seconds, iterations, exploitability_pct, stopped}'
```

Use the CSV settings and alternate which build goes first. Discard two
warmup pairs per case. The three extra menus use `hR7` with `raise_cap`
set to 1 except in `wide`, where it is zero.

| Menu | Pot / stack | River bets (%) | Raises (%) | Allow shove |
| --- | --- | --- | --- | --- |
| four | 10 / 75 | 33, 66, 125 | 50, 100 | No |
| wide | 100 / 800 | 10, 20, 30, 40, 50, 60, 75, 90, 110, 125 | 40, 90 | Yes |
| raise13 | 100 / 900 | 25 | 20, 30, 40, 50, 60, 75, 90, 110, 125, 150 | Yes |

Request the opening only for these menus except for `raise13`, where
`"lines": [[], ["bet:25"]]` includes the 13 replies.

## One pass for river folds and calls

On `Ah Qc 7d`, the same solution took about **0.84 seconds less** on
an M3 Max. You can leave Compact on Stock. When you face a river bet,
every opponent hand blocked by your cards is blocked whether you call
or fold. [Compact](../src/postflop/train/walk.rs) uses the
[showdown calculation](../src/equity/sweep.rs) to total the weights
of the remaining opponents. It multiplies that total by the fold payoff.
Both actions keep their own price, regret and probability.

**A** was [0.41.0](https://github.com/wth-lg/WSolver/releases/tag/v0.41.0).
**B** added [paired prices](https://github.com/wth-lg/WSolver/pull/555) to A.
The first two boards were held out of the initial timing trial.
Each line gives separate median seconds, the median of the six paired
time ratios and the final gap as a percentage of the starting pot.
We timed tree construction through the final strategy report, including
both best responses. The clock excluded reading the file and writing
results. All target runs finished within 60 seconds.

| Board | A (s) | B (s) | B/A | Rounds | Gap (% pot) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ah Qc 7d | 15.292 | 14.452 | 0.945 | 170 | 0.094364 |
| Th 9c 8h | 13.456 | 12.808 | 0.951 | 140 | 0.095710 |
| 2c 7d 9h 5h | 0.37150 | 0.33986 | 0.918 | 110 | 0.096386 |
| As 7d 2c 4h Qh | 0.00865 | 0.00874 | 1.010 | 70 | 0.068278 |

The small river was about 1% slower. The two large flops used about
1,568 MiB per process at peak either way. The median paired ratios for
peak footprint and resident memory both stayed within 0.01% of 1 on
those flops. The estimated bytes stayed identical on every board.

### What we checked

- All six target games, including the two pilot boards, had identical
  gap measurements, EVs, best responses, action values and strategy
  output. A fresh build of the PR gave the same results.
- At the two river leaves we compared 8,502,736 individual `f32` values
  bit for bit with separate evaluations. The cases included different
  fold and call investments, blocked hands and tiny weights. Rake, prize
  transfers, zero loss at showdown, very wide weight spans and potential
  overflow keep separate paths.
- All nine methods matched the old checkpoints and action reports on
  four smaller games with two settings each. These checks cover the
  games we ran. The timing table uses Stock only.

We also measured how much time a stricter early exit could save during
accuracy checks. Even if the remaining work were free, the median savings
on the two pilot flops would be only 1.32% and 1.03% in the instrumented
runs. We left that change out.

### Reproduce the fold and call comparison

Load the [Compact inputs](#compact-inputs) below with
`Tree::solve_compact_guarded` and the same timer boundaries. On the
two held-out boards use 300 rounds, 1,176 hands per seat and the
[range formulas](cfr-screen.md#rebuild-the-inputs). Use Range 4 for
`Ah Qc 7d`, 5 bb in the pot and 26 behind, with 50/75/100 percent
bets by street. Use Range 1 for `Th 9c 8h`, 6 bb in the pot and 42 behind,
with 67/50/75 percent bets. Keep all input weights at nine decimals.

The `order` column in the [paired measurements](fold-call.csv) records
the alternating launch order. For each board in
`confirm` and `controls`, discard one warm-up pair and keep all six
remaining pairs. The controls are the sampled turn (`paid`) and the
short river (`narrow`). Each river time is the median of nine fresh
processes per build in that pair. The pilot used `As 7d 2c` and `As Ts 5s` at 20 rounds
with one warm-up and four measured pairs each. Each pilot board also
ran once per build to the 0.1% target (`original`). These single pairs
are useful for checking the output. Use the repeated trials for speed.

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

## Button and blinds training

With four workers the [button and blinds trainer](button-and-blinds.md)
took a median **0.401 seconds** on this M3 Max, down from **0.982**.
The game, training deals, number of updates and strategy all stayed
the same. Chart pricing and the second training run for practice take
additional time.

The old trainer used multiple workers to visit deals. A single thread
then added up their results and updated every strategy. The new
[implementation](../src/table/late/train/partition.rs) lets the same
workers update different starting hands in parallel. All earlier
decisions for the same player and starting hand stay together. Each
row still receives contributions in the original deal order. Splitting
large allocations into slices avoids keeping hundreds of temporary
allocations around when the result is collected.

| Rule | Batches × deals | Workers | Pairs | Old (s) | New (s) | Median new / old |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Linear | 1,024 × 1,024 | 1 | 6 | 1.650 | 1.411 | 0.854 |
| Linear | 1,024 × 1,024 | 4 | 12 | 0.982 | 0.401 | 0.408 |
| Linear | 1,024 × 1,024 | 16 | 6 | 1.303 | 0.319 | 0.244 |
| Linear | 8,192 × 128 | 4 | 6 | 1.521 | 0.474 | 0.312 |
| Linear | 256 × 4,096 | 4 | 6 | 0.753 | 0.361 | 0.480 |
| Linear | 16 × 65,536 | 4 | 4 | 0.630 | 0.570 | 0.903 |
| DCFR | 1,024 × 1,024 | 4 | 6 | 1.114 | 0.452 | 0.403 |
| DCFR+ | 1,024 × 1,024 | 4 | 6 | 1.152 | 0.451 | 0.390 |

[All 60 pairs](late-speed.csv) include eight more short runs at one
and eight deals per batch. The new trainer took less time in every
pair. All 394,784 probabilities and the three coverage counters per
row fed the same Rust `DefaultHasher` in public node and hand order,
using exact probability bits. Every pair gave matching digests. The
two profiles used in practice also matched on all 28 charts, 390
exercises and 648 flop views of A♦ K♠ on A♥ 7♦ 2♣. A faster trainer
doesn't remove the [limits of the sampled strategy](late-cfr.md).

Each timing used a fresh process on macOS 27.3, Rust 1.99.1 in release
mode, with a 256 MiB cap to allow the largest batch. We warmed each
build once, then alternated which build ran first. The clock covers
`train_rule` including worker setup and final averaging, excluding
process launch, hashing and pricing. Compare the
[prior trainer](https://github.com/wth-lg/WSolver/blob/1daf6d0cd0c483fd0912c5ebc9fba1004b99b5a8/src/table/late/train.rs)
with the [new trainer](../src/table/late/train.rs) using each row's
seed, starting offset, threads, rule and batch settings.

In a separate seed 42 run with four workers, `/usr/bin/time -l`
reported maximum resident size of 24.8 → 24.7 MiB at 1,024 deals per
batch and 194.7 → 175.8 MiB at 65,536. All four runs showed zero
swaps. The CSV byte columns estimate trainer buffers and stacks,
excluding runtime and allocator overhead. Use the measured sizes
only as a guide for similar machines.

## Four-card Omaha call charts

Changing the price is cheaper than changing the ranges. For two complete
ranges on the test Mac, rebuilding the chart took **21.9 ms** with two
workers. Repricing all 178,365 possible callers on the existing chart
took **0.14 ms**. A single call value needs just the share and price.
These are [fixed-bet comparisons](omaha-calls.md). Training a betting
strategy takes additional work.

| Hands per seat | 1 worker, build (ms) | 2 workers, build (ms) | 2 workers, price scan (µs) |
| ---: | ---: | ---: | ---: |
| 64 | 0.066 | 0.068 | 0.08 |
| 512 | 0.226 | 0.227 | 0.46 |
| 1,024 | 0.402 | 0.380 | 0.88 |
| 4,096 | 1.595 | 1.400 | 4.00 |
| 178,365 | 31.671 | 21.919 | 143.63 |

Use an optimized build on the source checkout to repeat the measurements.

```sh
cargo build --locked --release --example omaha_calls
target/release/examples/omaha_calls
/usr/bin/time -l target/release/examples/omaha_calls 2c7d9hJsQs all 2
```

The [Rust example](../examples/omaha_calls.rs) writes nanoseconds. Change
`all` to a number from 64 through 4096 for two explicit, partly overlapping
ranges with weights from 0.1 to 0.9. Each row gives the median of nine
builds and the median of nine scans. The table takes the median of those
rows across three fresh processes and three boards, `2c7d9hJsQs`,
`Kh2sAs6cKc` and `9s8s7s6s5s`, on a 64 GiB M3 Max. Each build includes
range parsing or expansion, worker creation, hand scores, card removal and
sorting. The scan sums one price per live caller in one thread, only to
time that work. The timers exclude generating inputs, drawing frames
and writing the results. A separate full-range run of the last command
peaked at 40,599,552 resident bytes.

### Why the range size matters

The small chart checks hands directly. A full chart would have to visit
over 31 billion candidate pairs that way. Instead, sort hands by strength.
At each rank, count the opponent weight in weaker, tied and stronger
hands. Subtract the hands that share any of the caller’s four cards.
Correct for hands counted more than once using pairs, triples and the
identical four-card holding. Subtracting within groups of similar powers
of two in integer arithmetic protects small weights from cancellation.
Frequencies spread over many groups cost more passes.

During development, six alternating runs of each approach on the three
boards above gave **1.799 ms** for the direct comparison at 1,024 hands
per side and **0.365 ms** after the change, both with two workers. At 64
hands, the one-worker medians were 63.0 and 63.7 µs. The direct path stays
available for small or narrow inputs. Checks against more than 90 million
individual pairs included all overlap counts and a single legal opponent
with weight as small as the smallest positive binary64 value.

The complete ranges represent **22,012,024,650** ordered deals. The
command-line exports with one and four workers matched byte for byte.
The full JSON takes about 37 MB. One four-worker command including
serialization to `/dev/null` took 0.07 seconds wall time and peaked
at 44,859,392 resident bytes. Timing a real file also includes storage.

## Practice a sampled decision

How long does the solver take to price a single hand? On this Mac, the
median dropped from 2.96 ms to 2.33 ms with the build queue idle.
A typical question compares **two** such samples. Drawing a hand,
preparing the earlier strategies and painting the screen take extra time.

I measured the same deals again during builds and desktop checks. In
that run both hand and range pricing got slower overall. Use the table
to judge a particular workload. The two sessions alone cannot isolate
the cause of a difference.

### What changed

- With a known pair, draw the other seats around those cards. Avoid
  repeated work on the one fixed combination.
- For two legal actions, compute the positive regret shares directly.
  Keep the same six update rules and the same fallback for zero mass.
- Rank the live seats once per deal. Skip payout work for impossible
  subsets of players. Cards of earlier folders still block the deck.

All 24 runs agreed with the [training and response data](after-call.csv)
and [decision prices](reached.csv) on every field except time. That
includes the gains, estimated errors, deals accepted and fallback counts.
This checks a finite set of reproducible positions at the precision
of those files. A faster iteration alone says nothing about equilibrium.

### Results on Apple silicon

Each time is a median in milliseconds. **Saved** is the median of the
percentage saved on each matched input. A negative number means more
time. **Faster** counts inputs with a lower median in the new build.

| Session | Work | Game | Before (ms) | After (ms) | Saved | Faster |
|---|---|---|---:|---:|---:|---:|
| quiet | train | squeeze | 91.20 | 72.79 | 20.3% | 24/24 |
| quiet | train | call | 109.24 | 92.85 | 15.1% | 24/24 |
| quiet | train | limps | 199.45 | 192.00 | 3.6% | 24/24 |
| quiet | train | all | 109.24 | 92.85 | 15.1% | 72/72 |
| quiet | reply | squeeze | 56.17 | 46.45 | 17.2% | 24/24 |
| quiet | reply | call | 63.92 | 56.41 | 11.8% | 24/24 |
| quiet | reply | limps | 317.08 | 320.24 | -0.6% | 4/24 |
| quiet | reply | all | 63.92 | 56.41 | 11.8% | 52/72 |
| quiet | fixed | all | 2.96 | 2.33 | 22.3% | 80/80 |
| quiet | range | all | 12.34 | 11.46 | 12.1% | 32/40 |
| busy | train | squeeze | 123.13 | 76.37 | 38.1% | 24/24 |
| busy | train | call | 115.96 | 100.00 | 10.5% | 22/24 |
| busy | train | limps | 231.19 | 234.82 | 1.2% | 13/24 |
| busy | train | all | 132.17 | 100.00 | 18.0% | 59/72 |
| busy | reply | squeeze | 77.21 | 49.78 | 30.2% | 24/24 |
| busy | reply | call | 69.60 | 62.26 | 11.9% | 21/24 |
| busy | reply | limps | 392.96 | 423.62 | -3.7% | 10/24 |
| busy | reply | all | 84.11 | 62.26 | 16.6% | 55/72 |
| busy | fixed | all | 3.18 | 3.29 | -1.3% | 35/80 |
| busy | range | all | 13.39 | 15.16 | -14.3% | 3/40 |

- **Train** uses the flop Q♠ 8♥ 3♣ and one half-pot size. Squeeze
  leaves two players in a 23 bb pot, call leaves three in 8 bb,
  limps leaves six in 6 bb. Each uses six methods and four seeds
  (28190 to 28193). **Reply** fits and checks responses to each
  strategy on fresh deals. See the [method comparison](cfr-research.md#which-method-after-the-call).
- **Fixed** prices K♣ Q♦. **Range** prices all eligible hands. The
  KQo summary comes from the range calculation and contributes no
  extra time here. There are five [decisions](line-sampling.md),
  four repeats and two sampling methods per decision. Each repeat
  has one range and two fixed-hand calls per method. In the
  [raw timings](drill-speed.csv), input `4-2` means repeat four,
  second fixed-hand call.

### Repeat on this Mac

Measured December 30, 2026 on a 16-core M3 Max with 64 GiB of memory,
macOS 27.3 and rustc 1.99.1. I built separate source archives of
[0.79.0](https://github.com/wth-lg/WSolver/commit/4d6fba3850479f282de7b4d72cb5d858ec01fb7b)
and [the engine after #1105](https://github.com/wth-lg/WSolver/commit/c8ae2cbd584390da32f19bc395bd0bf497a95f7b).
Use these commands in each archive with eight solver workers.

```sh
cargo build --locked --release --example after_call
target/release/examples/after_call study 8 4
target/release/examples/after_call reach 8 4
```

For each session, run each pair six times, alternating which binary
goes first. The unprefixed timing columns are from the quiet session
with builds idle. The `busy_` columns are from the earlier session
with other builds and app checks in progress. Background system
activity continued in both.

For each of the 264 inputs, take the median of six times per binary
and calculate `100 × (1 − after / before)`. Then take the median
of each column across inputs in the group. The median of those
percentages can differ from the percentage calculated from the
two displayed times.
