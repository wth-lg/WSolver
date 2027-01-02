# Choosing a method in Turn lab

Keep **DCFR+ with 64 rounds** for a first look. Read **Local gap** before
deciding whether a close choice matters. To test the method on your own
cards, open **Compare solves → All methods → Run all nine**. The app keeps
your original result and runs each candidate from scratch. Each gets
the full round limit, even if you set a goal for the original solve.

**Method guide** on the first Turn lab screen gives a faster way to see
what happened on other boards. Here is how to read that comparison.

## What the number means

Give one player the best possible reply to the other player's average
strategy. Let the replier use their own cards, the public cards and the
action history. They learn the river only when it arrives. Repeat for the
other seat. The local gap is half the sum of these two improvements.
On a 10 bb turn pot, gains of 0.03 and 0.01 bb give a gap of 0.02 bb,
or 0.2% of the pot. A lower number leaves less room to improve.

The calculation covers the two remaining players, the chosen turn and
river actions and **every legal river**. Earlier strategies stay fixed.
The gap says nothing about a different bet size, an incorrect preflop
range or the quality of the original flop solve. We measure the entire
reached distribution. A particular hand can still have a close decision
or very little support. The displayed opening check percentage weights
each hand by its conditional probability, including card removal.

## The comparison

We measured 17 boards with two starting pots and two flop histories
per board. Each of these 68 setups has three river menus. They allow
a checkdown, a bet without a raise or a bet with a raise. That makes
204 distinct games. A setup with two dealt players has no other
private cards to account for. With six dealt and four folds, the
calculation includes the four folded ranges.

For each game we trained nine rules. We kept all results, rotated the
starting rule across cases and menus, and measured at eight checkpoints
without early exit. The order of the hands, actions, estimated earlier
strategies and the turn pot are the same for each candidate in a game.
The groups contain repeated decisions on the same boards. Treat them as a description of these boards. Extrapolating to all
possible poker games would require a different sample.

| Cases in More boards | Rounds | Games | DCFR+ lowest | DCFR+ median gap | DCFR+ largest gap |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1–20, first five boards | 64 | 60 | 42 | 0.054492% | 0.636504% |
| 21–36, next four boards | 64 | 48 | 36 | 0.068984% | 0.468818% |
| 37–68, eight fresh boards | 256 | 96 | 37 | 0.007751% | 0.096218% |

The first two groups agreed on a useful starting method at 64 rounds.
The last group changes the boards and the round count. To isolate the
effect of more training, we also repeated the **same 108 games** from
the first two groups for 256 rounds with three methods.

| Method | Lowest gap out of 108 | Median | Largest | At most 0.01% |
| --- | ---: | ---: | ---: | ---: |
| Stock | 16 | 0.006969% | 0.073174% | 66 |
| HS-15 | 50 | 0.005768% | 0.067824% | 67 |
| DCFR+ | 42 | 0.005708% | 0.064989% | 71 |

HS-15 had the lowest gap on 26 of 36 forced checkdowns in this repeat.
That was a reason to ask a narrower question on new boards. Before
running them we specified that HS-15 had to beat DCFR+ more often than
it lost, have a lower median and no larger worst gap, and lead at least
as often as any of the nine methods.

### Should WSolver switch for forced checkdowns?

On the **32 fresh checkdowns**, HS-15 beat DCFR+ 20 times and led all
nine rules on 16 games. Its median was lower. The largest gap was
higher, and it reached 0.01% less often. That failed our worst-case
criterion, so we kept the same starting method.

| 256 rounds, forced checkdowns | Median | Largest | At most 0.01% |
| --- | ---: | ---: | ---: |
| HS-15 | 0.002868% | 0.021135% | 25 of 32 |
| DCFR+ | 0.003743% | 0.016123% | 30 of 32 |

Across all 96 fresh games HS-15 had the smallest maximum at 0.059417%.
DCFR+ had the smallest median and reached 0.01% on 59 games. These
answers differ because each question rewards a different property.
Try both on your own position if the distinction matters.

## Why offer nine methods?

All nine use the same counterfactual action values and alternate the
player being updated. They differ in how they keep old regrets, weight
earlier rounds or predict what a new round will look like. Read the
[coefficients](../src/postflop/update.rs) alongside the [turn training
loop](../src/table/turn/train.rs).

- [CFR+](https://arxiv.org/abs/1407.5042) clips accumulated regret at
  zero. Our CFR+ uses linear averaging without delay.
- [DCFR](https://arxiv.org/abs/1809.04040) discounts positive and
  negative regrets separately. **Stock** uses the project's original
  schedule and a different average.
- [HS-15 and HS-30](https://arxiv.org/abs/2404.09097) change the
  discounts during the planned run. The value at round 64 of a
  256-round HS-15 run differed from the end of a 64-round run in
  all 108 repeated games. Stock and DCFR+ matched in all 108.
- [DCFR+ and PDCFR+](https://arxiv.org/abs/2404.13891) use discounting
  and clipping. PDCFR+ also predicts the next update. In WSolver
  **PCFR+** and **PDCFR+** use the latest local regret as a prediction.
  The **Half** experiment halves that prediction with PCFR+ averaging.
  This differs from the averaging in [Nguyen and colleagues](https://arxiv.org/abs/2611.02521).
  A result for matrix games does not give the same guarantee here.

Averaging strategies inside one method is part of training. WSolver
never mixes the final recommendations from different methods. The
comparison helps you decide when to invest in a longer run.

## Reproduce a position

From the source directory, run the [linked board example](../examples/linked_board.rs).
For the 4-bet lesson, the following writes 216 observations, from
three menus, nine methods and eight checkpoints.

```sh
cargo run --locked --release --example linked_board -- joint compare 2 64 8 > turn.csv
```

To isolate one method on the first fresh board, try

```sh
cargo run --locked --release --example linked_board -- joint compare 37 256 6 hs-15
```

Match rows by cards, number of dealt seats, flop action, river menu,
method, planned rounds and checkpoint. The first two sets used eight
workers and the two longer sets used six. The time column includes gap
measurements and excludes setup. The desktop all-method run checks the
gap once at the end. Compare the final quality at the same settings.
Elapsed time will vary with other work on the Mac.

Only final rows include strategy values, reply gains and the opening check
frequency. The last four columns always refer to K♣ Q♦. If the board
blocks that hand the fields stay empty, even when the app offers another
example. A value in bb in these columns starts at the turn. Earlier
payments are already in the pot.

[Release 0.85.0](https://github.com/wth-lg/WSolver/releases/tag/v0.85.0)
includes the CSV files, the Rust summary program and the Mac timings.
The first, follow-up and fresh files give 1,836 fits used in **Method
guide**. The longer repeat adds 324 fits. Together the 2,160 fits
give 17,280 checkpoint rows. Rebuild the data table from the release
downloads with

```sh
rustc --edition 2024 -O turn_summary.rs
./turn_summary first.csv confirm.csv fresh.csv > numbers.rs
rustfmt --edition 2024 numbers.rs
```

Compare the result with the [desktop table](../src/desktop/workspace/tools/deep/solve/board/joint/lesson/guide/numbers.rs).
A full checkpoint series counts once in that table. The fastest
way to try a different hand is **More boards → Edit cards**.

## What the two-player shortcut saves

When only two players were dealt in, the engine orders hands by strength,
tracks blocked cards and keeps a single deal factor per river. With
actual folded ranges it includes the extra card correlations. Using
the simpler two-player calculation after four folds would change the game.

We compared both implementations on the same two-seat turn with 1,128
hands per player, a half-pot bet on each street, 12 DCFR+ rounds and
eight workers on an M3 Max. The opening frequency, first seat's expected
value and local gap agreed to ten decimal places.

| Measurement | Earlier dense version | Ranked hands |
| --- | ---: | ---: |
| River matrix payload | 448,727,424 bytes | 0 bytes |
| Median setup | 38.80 ms | 6.31 ms |
| Median training and gap | 450.20 ms | 47.57 ms |
| Median opening inspection | 18.65 ms | 2.88 ms |
| Peak resident bytes in the measured processes | 578,109,440 | 126,713,856 |

Times are medians from five alternating runs per implementation. Peak
resident memory includes other process allocations. The in-app budget
covers numerical arrays and can be lower than Activity Monitor. These
measurements describe one tree. More raises, earlier folds and other
ranges change the costs. See [the earlier board experiments](board-methods.md)
for results with a single betting round.
