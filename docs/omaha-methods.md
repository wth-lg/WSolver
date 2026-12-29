# Which method should I use for Omaha?

Keep **Stock** as a starting point. Try **PDCFR+** on a small bluffing
game and **DCFR+** on a river with raises. Compare on your own game before
choosing a method for a series of solves.

With four hands on each side and two opening sizes, Stock needed 1,504
rounds to meet a 0.001% pot goal. PDCFR+ needed 96. With sixteen hands
on each side and two raise sizes available, Stock reached a 0.05% goal in
160 rounds and PDCFR+ needed 416. These games have different goals.
Compare methods **within a row**.

## Ten games on an M3 Max

The [180 measurements](omaha-methods.csv) cover two questions. With a
fixed number of updates, which average strategy left the least room for
the players to improve? With a common goal, which reached it first at
a scheduled check? The first column of results uses 128 rounds, except
for 64 on the flop. The right side comes from separate runs.

| Game | Deals | Smallest fixed-round gap | Goal in % of pot | Round limit | First to meet goal | Rounds |
| --- | ---: | --- | ---: | ---: | --- | ---: |
| bluff | 2 | PDCFR+ | 0.001 | 4,096 | PDCFR+ | 64 |
| menu | 16 | PDCFR+ | 0.001 | 4,096 | PDCFR+ | 96 |
| bets | 16 | DCFR+ | 0.001 | 4,096 | DCFR | 352 |
| raise | 16 | HS-15 | 0.01 | 4,096 | DCFR+ | 384 |
| turn | 80 | HS-30 | 0.01 | 4,096 | HS-15, HS-30, DCFR+, PDCFR+ | 32 |
| both | 640 | PDCFR+ | 0.1 | 768 | PDCFR+ | 64 |
| flop | 3,280 | HS-30 | 0.5 | 256 | All nine | 32 |
| shallow | 16 | PDCFR+ | 0.01 | 4,096 | PDCFR+ | 32 |
| deep | 80 | PDCFR+ | 0.05 | 1,024 | PCFR+, PDCFR+, Half | 96 |
| field | 173 | DCFR | 0.05 | 2,048 | Stock, DCFR+, DCFR | 160 |

**84 of 90** attempts met the goal. All six misses were on `bluff`.
PCFR+ and Half took 96 rounds there. The six methods without forecasts used all
4,096 rounds and still left gaps between 0.0032% and 0.0093%.
PDCFR+ came first alone in four games and tied for first in three.
The flop tie tells us only that all nine passed the first check. Tiny
differences near floating-point zero have little practical meaning.

On `menu`, the mean time for Stock was 1.54 ms and for PDCFR+ 0.125 ms.
On `field`, Stock averaged 9.36 ms and PDCFR+ 23.94 ms. A shorter run
can still be more costly per round. These short timings vary with system
load. Use repeated runs if the times are close.

## What changed inside the solver?

The [poker-ai.org introduction](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
describes how a player learns from actions they could have taken. Here the
forecast is local. For example, if calling did better than the current mix,
the learner can give that last advantage extra weight when picking its next
mix. It makes no guess about an opponent’s hidden cards.

For round `t` starting at 1, let `d` be the new counterfactual regret for
one action. The [Omaha update](../src/equity/omaha/postflop/sweep/train.rs)
retains `R = max(0, k(t−1) × R + d)`. It chooses the next strategy using
`max(0, k(t) × R + λ × d)` for each action, normalized across the decision.
Zero total weight gives uniform play. The average counts the strategies
actually played, weighted by the player's own probability of arriving
and by `t^γ`.

| Method | Retention k(s) | Forecast λ | Average γ |
| --- | --- | ---: | ---: |
| PCFR+ | 1 | 1 | 2 |
| PDCFR+ | s^2.3 / (s^2.3 + 1) | 1 | 5 |
| Half | 1 | 0.5 | 2 |

The [shared Rust coefficients](../src/postflop/update.rs) use the two
discount steps in [Xu et al.](https://arxiv.org/html/2404.13891v2#S2.T1)
and their [published implementation](https://github.com/rpSebastian/PDCFRPlus/blob/d81089530a2a14dc3318984c828393ebcea139ee/pdcfrplus/cfr/pdcfr_plus.py).
Half isolates forecast strength by keeping PCFR+ averaging. The
[alternating study by Nguyen and colleagues](https://arxiv.org/html/2611.02521v1#A2.SS3)
also considers the last strategy and a different weighted average. Our
measurements use a single played average throughout. See the
[method comparisons and limitations](cfr-research.md#what-the-experiments-measured).

Omaha uses 64-bit values. The [training pass](../src/equity/omaha/postflop/sweep/pass.rs)
borrows the action-value buffer for its predictions. At a checkpoint it
moves those predictions into the profile sums it just finished reading.
This frees the buffer for the actual action values. On `field`, all nine
methods project the same 2,167,200 bytes for training. A separate 64-bit
forecast for each of its 752 action cells would add 6,016 bytes. The
estimate includes the prepared layout and worker stacks. Borrowed inputs,
allocator overhead and the rest of the app are outside that figure.

## Repeat the comparison

```sh
cargo run --release --locked --example omaha_sweep -- --methods 3 > methods.csv
```

Recorded on Apple M3 Max, 64 GiB, macOS 27.3, Rust 1.99.1. The
[example](../examples/omaha_sweep/methods.rs) uses one worker. OOP
updates first and IP sees that update in the same round. It prepares each
[game](../examples/omaha_sweep.rs) once, trains a fresh warm-up strategy,
independently re-evaluates that strategy and checks equality with its report.
`mean_ns` averages three new training runs, including accuracy checks and
dropping the results. It excludes initial preparation and warm-up.
The 512 MiB and two-billion-unit work limits apply to each training run.
`work` projects the whole limit in rounds even after early success.

Every deal combines a compatible pair of hands and a legal runout in the
specified game. Each best response respects what that player can observe.
The chip gap is 100 times the mean of the two gains divided by the starting
pot, 220 chips for `deep` and 100 otherwise. A blank goal means the run
used the fixed horizon. With a goal, checks occur every 32 rounds and at
the limit. The gap can rise again. The declared limit affects both HS
schedules, so match it when comparing to the Mac interface.

A low gap measures the whole game under the specified betting rules.
Two methods can still mix differently on a particular hand. Check the
action values too. In the separate prize example, a third player sits
out and shares the prize pool. The reported mean gain uses prize units.
The two active seats can change that player's expected prize, so the
two-player zero-sum convergence argument does not apply.
