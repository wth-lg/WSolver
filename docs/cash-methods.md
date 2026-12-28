# Which method reached the Ready cash target sooner?

**Start with Stock, the Compact default.** In the raised pot on `As 7d 2c`,
DCFR+ finished sooner in all four timed pairs. On `Jh Th 8c` in the same
pot, Stock finished sooner in all four. In the limped pot on that second
board, DCFR+ finished sooner in three pairs. [Ready cash](local-tools.md#ready-cash)
opens the saved Stock results. The times below measure new solves.

All 120 runs reached the target. For each seat, we measured how much
it could gain by playing the best response to the other seat's strategy.
The [gap](cfr-research.md#what-a-small-gap-tells-you) averages those gains.
The target was at most **0.1% of the starting pot**.

## Read the results

A pair runs both methods on the same game. Rounds and median
seconds appear in **Stock / DCFR+** order.
Divide DCFR+ seconds by Stock seconds **within each pair**, then take
the median of the four ratios. **Below 1 favors DCFR+.** The next column
gives the median for each launch order, two pairs each.

| Pot and board | Rounds | Seconds | Ratio | Stock first / DCFR+ first | DCFR+ sooner |
| --- | ---: | ---: | ---: | ---: | ---: |
| Raised As 7d 2c | 120 / 90 | 23.58 / 14.38 | 0.661 | 0.769 / 0.652 | 4/4 |
| Raised Jh Th 8c | 130 / 170 | 20.69 / 30.71 | 1.483 | 1.595 / 1.406 | 0/4 |
| Raised Kc 8c 3c | 100 / 110 | 16.80 / 18.92 | 1.120 | 1.102 / 1.120 | 1/4 |
| Raised 9s 9d 4c | 110 / 100 | 17.54 / 15.54 | 0.942 | 1.062 / 0.841 | 3/4 |
| Limped As 7d 2c | 180 / 190 | 34.48 / 32.58 | 1.140 | 0.978 / 1.140 | 2/4 |
| Limped Jh Th 8c | 150 / 140 | 24.94 / 23.51 | 0.921 | 0.921 / 0.957 | 3/4 |
| Limped Kc 8c 3c | 140 / 120 | 25.73 / 21.32 | 0.844 | 0.846 / 0.844 | 4/4 |
| Limped 9s 9d 4c | 130 / 120 | 24.63 / 21.88 | 0.984 | 0.984 / 0.962 | 3/4 |
| Raised As 7d 2c 4h | 100 / 100 | 0.341 / 0.359 | 1.003 | 1.980 / 1.003 | 2/4 |
| Limped As 7d 2c 4h | 70 / 70 | 0.262 / 0.244 | 0.934 | 0.815 / 0.939 | 2/4 |
| Raised As 7d 2c 4h Qh | 70 / 50 | 0.00993 / 0.01005 | 1.007 | 1.007 / 1.370 | 2/4 |
| Limped As 7d 2c 4h Qd | 30 / 30 | 0.00646 / 0.00651 | 1.001 | 1.001 / 0.758 | 2/4 |

Pairing matters. On the limped ace-high flop, dividing the two median
times gives 0.945. The four paired ratios were 0.650, 0.977, 1.303 and
1.306. Their middle two average to 1.140, reversing the ranking.

For each street we took the geometric mean of the game ratios, giving
each game equal weight. Rounds count each game once. The last three
columns count where DCFR+ was faster by pair, by game median and by
both launch orders within the same game.

| Street | Rounds | Ratio | Stock first / DCFR+ first | Pairs | Case medians | Both orders |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Flop | 1,060 / 1,040 | 0.987 | 1.009 / 0.967 | 20/32 | 5/8 | 4/8 |
| Turn | 170 / 170 | 0.968 | 1.271 / 0.970 | 4/8 | 1/2 | 1/2 |
| River | 100 / 80 | 1.004 | 1.004 / 1.019 | 4/8 | 0/2 | 0/2 |

The overall flop ranking flipped with run order. Even with identical round
counts on the raised turn, individual ratios ranged from 0.36 to 3.60.
Four pairs on a shared Mac give little evidence for a small timing edge,
especially on millisecond rivers. Some games follow the same line.
The results cover only these boards and betting options.

## What changed at the table?

A round updates the big blind first and the button second. Stock keeps
signed regrets, a running score for each action. DCFR+ clips negative
scores to zero and gives recent play more weight in the average.
Both [updates](https://github.com/wth-lg/WSolver/blob/686090e0dc72bead570735d4478b83bca46ffc67/src/postflop/update.rs)
weight play by the player's chance of reaching the decision. Compact
checks the **average strategy** at round 1 and multiples of 10.
DCFR+ saved 30 rounds on the raised ace-high flop and needed 40 more
on the raised `Jh Th 8c` flop.

On the raised river with 20 big blinds (bb) in the pot, Stock stopped
at 0.06828% after 70 rounds and DCFR+ at 0.09859% after 50 rounds.
With `Ac 6d` the big blind shoved 30.5% with Stock and 20.7% with DCFR+.
Checking was worth about 0.025 bb more than shoving against Stock's
button and 0.028 bb more against the DCFR+ button. Compare both actions'
expected values (EVs) before copying a frequency. A small overall gap
allows larger differences on individual hands.

[Classical CFR](https://proceedings.neurips.cc/paper/2007/file/08d98638c6fcd194a4b1e6992063e944-Paper.pdf)
shows how the average strategy approaches equilibrium as both players’
average regrets vanish in two-player zero-sum games with perfect recall.
[Keshavarzi and Navidi](https://www.nature.com/articles/s41598-026-71749-y)
found that the current DCFR strategy oscillated and was more exploitable
than the average in Kuhn and Leduc poker. [Li and Huang](https://arxiv.org/abs/2611.36410)
give conditions for the latest strategy to converge under one
scale-invariant predictive rule in two-player zero-sum matrix games. Their stability
test does not cover these poker updates.

## How the comparison worked

We fixed all twelve [20 bb games](https://github.com/wth-lg/WSolver/tree/686090e0dc72bead570735d4478b83bca46ffc67/assets/cash)
in advance. The button raised to 2.5 bb and got called (5 bb pot) or
limped and saw a check (2 bb pot). We kept the original preflop chart,
which assumes a checkdown. Each later study uses the saved hand weights
after the preceding actions and cards. Both methods started each turn
and river from the same earlier Stock play.
Both seats could bet half pot on flop and turn and 75% on the river,
with a 95% stack threshold for going all in. No raises or rake.
Compact used physical deals, f32 storage and 16, 4 or 1 requested
workers on flops, turns and rivers respectively. Limits were 500 rounds,
60 seconds and 2,048 MiB including reports.

We planned five pairs per game, one fresh process per solve. We shuffled
within streets, reversed game order each pass and alternated the starting
method across games and passes. Pair 0 warmed up both methods. We counted
pairs 1–4 if both reached target. All qualified.

On a shared M3 Max (16 CPU cores, 64 GiB, macOS 27.3, Rust 1.99.1),
wall time ran from tree construction through the completed unguarded
Compact solve with reports. Input parsing, output and app startup fall
outside that interval. Median process peak RSS by game and method was
1,568.45–1,568.78 MiB on flops, 16.55–16.58 on turns and 4.17–4.21 on
rivers. RSS measures resident memory for the whole process.

[All 120 observations](cash-methods.csv) list launch order, pair and
position. `wall_s` is seconds and `peak_rss_bytes` comes from macOS
`/usr/bin/time -lp`. For each seat (`bb` big blind, `btn` button),
`gain` equals best-response EV (`br`) minus strategy EV within rounding,
all in big blinds. Check that EVs sum to the pot and that
`gap_pct = 50 × (bb_gain + btn_gain) / pot_bb`. Stock matched the saved
rounds, gaps, EVs and gains within rounding. Across the twelve games the
largest change in either seat's starting EV was under 0.00082 bb.

## Repeat the raised river

Use the [source tree](https://github.com/wth-lg/WSolver/tree/686090e0dc72bead570735d4478b83bca46ffc67)
with the same Rust sources, lockfile and assets as
[the measured revision](https://github.com/wth-lg/WSolver/commit/e69cb2454eec5331b1aad102d0aebb5b3e9bc316).
The separate input files come with the source. From its root with Rust
and `jq`, check the two results and the hand above. In both `strategy`
and `ev`, check comes first and shove second. Timing the whole command
would also count input and output.

```sh
cargo build --release --locked --bin wsolver
for method in stock dcfr-plus
do
  jq '(.limits | del(.compact)) + {
    board, oop_range: .oop, ip_range: .ip,
    pot: (.pot | tonumber), stack: (.stack | tonumber), threads: 1,
    target_exploitability: 0.1, raise_cap: 0, allin_threshold: 0.95,
    river: {bet: [75], allin: false}, river_ip: {bet: [75], allin: false}
  }' assets/cash/hu20-v1/raise-as7d2c-4h-qh.json |
    target/release/wsolver solve-compact - "$method" |
    jq '{method_key, stopped, iterations, exploitability_pct, ev_chips, gains_chips,
      hand: (.nodes[0].combos[] | select(.cards == "Ac6d") | {strategy, ev})}'
done
```
