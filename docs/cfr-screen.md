# Why Linear CFR and a late discount stayed experimental

**Start with Stock in Compact.** [Try DCFR+](local-tools.md#compare-training-methods)
on games you solve often. Both ship in Study. Two proposed additions,
full-width Linear CFR (LCFR) and a late change to Stock, stayed experimental.

## What counted as a finish

Each check measured how much each player could gain by switching alone to a
best response against the frozen average strategy. The [gap](cfr-research.md#what-a-small-gap-tells-you)
in percent is `50 × (gain OOP + gain IP) / starting pot`. The first check at
or below **0.1%** counted. Checks ran after round one, every tenth round and
at the limit. Separate fixed-round runs disabled early success.

One shared Mac with an M3 Max ran fresh release processes one at a time.
Elapsed seconds run from tree construction through the completed Compact
report, including both responses. They exclude launch, input parsing and
writing results. Each timed benchmark allowed 60 seconds and 2,048 MiB, with
16 CPU workers except one on the river. All used physical cards, f32 tables,
no rake, no locks and at most one bet per street. Both seats used the same
pot percentages. Bets reaching 95% of the stack became all-ins, with no
extra shove option. Pot and stack behind per seat are in bb.

## Linear CFR on four familiar deals

We added LCFR locally to `cf2e19a1d062c298940adaf218b8eb31c7bd84c7`.
Read each triple as **Stock / LCFR / DCFR+** (A / B / C). Each method ran
once for 60 rounds and once to target with a 300-round cap per development
deal. The launch order column applies to both runs.

| Deal and board | Pot / stack | Bets from here | Order | Gap at 60 (%) | Rounds to target | Seconds to target |
| --- | ---: | --- | --- | --- | --- | --- |
| narrow · As 7d 2c 4h Qh | 20 / 10 | 75 | ABC | 0.1144 / 0.1569 / 0.0837 | 70 / 70 / 50 | 0.00948 / 0.00943 / 0.00813 |
| paid · 2c 7d 9h 5h | 5 / 97.5 | 33 or 75, then 50 or 100 | BCA | 0.2312 / 0.6110 / 0.2016 | 110 / 290 / 110 | 0.591 / 1.013 / 0.662 |
| mono · As Ts 5s | 14 / 63 | 33 / 50 / 100 | CAB | 0.5025 / 1.2620 / 0.7522 | 150 / 270 / 150 | 17.44 / 39.15 / 16.05 |
| ace · As 7d 2c | 5 / 17.5 | 50 / 50 / 75 | ACB | 0.3725 / 1.2728 / 0.3026 | 120 / 270 / 90 | 17.46 / 39.34 / 15.10 |

All 12 target runs succeeded. The plan also required LCFR to match or beat
Stock’s round count on both flops and keep its gap at round 60 at or below
`max(0.1%, 1.25 × Stock gap)` on every deal. It took more rounds on both
flops and missed all four limits, with gaps 1.37 to 3.42 times Stock’s.
We stopped before the follow-up. One observation per condition cannot
establish a speed ranking.

## Keeping more negative regret after round 50

We added **Late** locally to `11f098e6ebbd280580ef72623421e00cfaec7125`.
Here **A / B / C** means **Stock / Late / DCFR+**. Each synthetic flop had
one excluded warm-up trio and six timed trios capped at 500 rounds. Start
with ABC, BCA, CAB, CBA, ACB, BAC and rotate left one place per table row.
Divide each successful B or C time by the successful A time in the same trio.
Take the median of those ratios per flop. **Below 1 favors the alternative.**
Rounds show successful runs only.

| Deal and board | Pot / stack | Flop / turn / river | Range | Rounds A / B / C | B/A | C/A |
| --- | ---: | --- | ---: | --- | ---: | ---: |
| rain-dry · Ah 6c 3s | 6 / 24 | 33 / 50 / 75 | 1 | 250 / 210 / 310 | 0.8023 | 1.2705 |
| rain-high · Qh Jd 5s | 14 / 91 | 50 / 75 / 75 | 2 | 170 / 170 / 150 | 1.0716 | 0.8677 |
| two-broad · Kd 9d 5c | 5 / 17.5 | 50 / 50 / 75 | 3 | 150 / 150 / 140 | 0.9902 | 0.9677 |
| two-low · 8h 6h 3c | 10 / 99 | 33 / 66 / 75 | 4 | 170 / 160 / 130 | 0.9662 | 0.7684 |
| mono-high · As Ts 5s | 14 / 63 | 33 / 50 / 100 | 4 | 150 / 150 / 150 | 1.0065 | 1.0582 |
| mono-mid · Jd 8d 6d | 2 / 19 | 50 / 50 / 75 | 1 | 150 / 150 / 130 | 1.0058 | 0.7895 |
| pair-high · Qh Qc 5h | 10 / 35 | 66 / 33 / 75 | 2 | 140 / 140 / 120 | 0.9881 | 0.9001 |
| pair-low · 7s 7c Jd | 8 / 56 | 50 / 50 / 50 | 3 | 160 / 160 / 130 | 1.0063 | 0.8112 |

**143 of 144 timed runs hit the target.** In trio 5 on rain-dry (ACB),
DCFR+ reached the deadline at round 300 with a 0.102017% gap. That left
five C/A pairs on that board and all six B/A pairs. We assigned no finish
time to the miss. DCFR+ took over 15% longer than Stock in four of those five pairs.

The geometric mean of the eight unrounded board medians gave each board
equal weight. Late won **4/8** with a ratio of **0.9767** across 48 pairs.
DCFR+ won **6/8** with **0.9170** across 47 successful pairs. Late needed
at least six wins and a ratio at most 0.90. It passed the other checks.
All Late/Stock pairs finished with matching memory estimates. Late took
over 15% longer than Stock in at most two of six trials on any flop. Three
would have ruled it out. For peak resident memory and footprint, no board
median ratio exceeded 1.02 and neither geometric mean exceeded 1.01.

Launch order and machine load can affect timing. The [Ready cash comparison](cash-methods.md)
and [adaptive study](adaptive-study.md) used different test sets.

## Rebuild the inputs

- **Ranges 1–4.** Use all 1,176 two-card hands clear of the flop. Let `l,h` be
  lower and higher ranks (2 through 14), `P,S,C` indicators for a pair, same
  suit and rank difference of one or two, and `Q = l+h+8P+3S+2C`. Apply the
  weights below, divide by each seat’s maximum and round to nine decimals.
  **mono** reuses **mono-high**.
- **ace** and **narrow** use the exact `oop` and `ip` strings in the saved
  [raised flop](../assets/cash/hu20-v1/raise-as7d2c.json) and
  [raised river](../assets/cash/hu20-v1/raise-as7d2c-4h-qh.json), respectively.
- **paid** borrows only weights from a [sampled preflop game](../src/table/sampled.rs).
  Use uniform ranges, stacks `[6500, 4000]`, button 1, blinds 50/100, no ante,
  limps and raise-to menus `[250], [775], []` with shoves at each step.
  Set tree limit 256, seed 42, 64 batches of 8,192 proposals and leave other
  defaults. For button raise to 250, big blind raise to 775, button call,
  multiply each hand’s own average action probabilities. Remove flop conflicts,
  divide each seat by its maximum, cast to f32, then remove hands containing
  5h. This leaves 1,128 hands each. The turn pot and stacks are synthetic.
  There is no intervening flop action filter.

| Range | Out of position (OOP) | In position (IP) |
| --- | --- | --- |
| 1 | `46−Q` | `Q` |
| 2 | `(5+l+9C+11S)²` | `Q²` |
| 3 | `2Q+((l+h) mod 5)` | `19+3h−2l+20P` |
| 4 | `Q²(3+S)` | `h²+6l+2+3C` |

## What changed each round

In each [alternating round](../src/postflop/train.rs), OOP updates first. IP sees that update.
Start regret `R` and strategy sum `S` at zero per hand and action. Play in
proportion to positive regrets, uniformly if none are positive. Let `d` be
the action value minus the mix value, weighted by chance and opponent reach.
For the probability `p` just played and own reach `w`, update `R ← kR+d`
and `S ← aS+wp`. Normalize the strategy sums for evaluation.
Round `t` starts at 1, `n = t−1` and
`D(x) = x^1.5 / (1+x^1.5)`.

| Method | k for positive old R | k for negative old R | a | After adding d |
| --- | --- | --- | --- | --- |
| Stock | D(t) | 1/2 | `(t/(t+1))³` | Keep sign |
| Late | D(t) | 1/2 through round 50, then `√t/(1+√t)` | `(t/(t+1))³` | Keep sign |
| LCFR | n/t | n/t | n/t | Keep sign |
| DCFR+ | D(n) | — | `(n/t)⁴` | Clip at zero |

The [shipping updates](../src/postflop/update.rs) provide the two controls.
LCFR gives round `s` weight `s/t` in both sums after round `t`, equivalent
in exact arithmetic to [Brown and Sandholm’s linear weights](https://arxiv.org/pdf/1809.04040)
up to a common scale. DCFR+ follows [Xu et al., Table 1](https://arxiv.org/html/2404.13891v2#S2.T1).
Neither identity predicts how quickly these alternating f32 runs finish.

**Checks outside the timings.** Late matched Stock through round 50. On
**narrow** their reported rows still matched at 51. At 60 on **ace** the
Stock / Late / DCFR+ gaps were 0.3725 / 0.3814 / 0.3026%.
The **tiny** LCFR check used one worker and limits of 128 MiB and 10 seconds
on `2c 7d 9h 5s`, pot 10, stack 18, a 50% turn bet and a checked river.
OOP held `AcAd:0.75,KsKd:0.5,6d8c,5c4c:0.25`
and IP held `QcQd:0.5,AcTs,6d6c:0.25,KhKd:0.75` (unmarked weight 1).
Independent enumeration of 13 legal pairs × 44 rivers reproduced both players’ values
and best responses within 0.000007 bb at rounds 1, 2, 3, 4, 8, 10, 20, 40 and 60.
