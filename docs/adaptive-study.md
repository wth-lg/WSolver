# Does adapting the CFR prediction save time?

**Start with Stock in Compact.** If you solve a tree often, [time DCFR+ on the
same spot](compact-experiment.md) with the same workers and gap goal. Both
reached every target here. The APDCFR+ v2 trial beat PDCFR+ on time in 21 of
29 paired new spots and beat Stock in just two. Compact still offers
[nine methods](compact-mac.md). Its Half uses a fixed half prediction.
Study starts on Native. The adaptive rules and fixed-nine control run only
in the research kit.

The [poker-ai article](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
suggests comparing actions after a hand. The [Reddit reply](https://www.reddit.com/r/Poker_Theory/comments/1inpk8x/comment/p04s7zg/)
suggests building the tree and trying DCFR or CFR+. [Brown and Sandholm](https://arxiv.org/abs/1809.04040)
show why changing the weights on past rounds can help. Which update gets
there first depends on the game and the measurement. [Nguyen et al., §9.2](https://arxiv.org/html/2611.02521v1#S9.SS2)
found DCFR+ fastest on their heads-up no-limit subgames. They counted a hit
by either the latest strategy or the HS30 average. Here only the trained
average qualifies.

## What reached the target?

We tested ten synthetic board families, each on the flop, turn and river,
plus four families from the [earlier study](sap-study.md). The [gap](cfr-research.md#what-a-small-gap-tells-you)
averages both players’ gains from a best response. Targets were 0.1%, 0.03%
and 0.01% of the pot respectively, with caps of 500, 1,250 and 3,000 rounds.
We checked round one, every tenth round and the cap. Gaps can rise again.

| Method | New hits / 30 | Rounds | Trainer ms | Prior hits / 12 | Rounds | Trainer ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stock | 30 | 239.2 | 67.0 | 12 | 181.0 | 45.6 |
| DCFR+ | 30 | 233.0 | 67.3 | 12 | 190.3 | 49.6 |
| PDCFR+ | 29 | 511.0 | 153.8 | 12 | 390.6 | 104.8 |
| Adaptive v2 | 29 | 368.2 | 115.3 | 12 | 321.8 | 88.1 |
| Fixed nine | 29 | 365.6 | 104.1 | 12 | 320.5 | 82.0 |
| v1 diagnostic | 0 | — | — | 0 | — | — |

Hits require success in the warmup and all five timed processes. Rounds
and times are geometric means of case medians over the **29 new and 12 prior
spots** completed by the first five methods. Trainer time includes setup
and reports, excluding preflight. On the remaining flop T♥ J♠ 6♦, Stock hit at
270 rounds and DCFR+ at 350. Adaptive v2 stopped at 500 with a 0.1191% gap.

On the 29 paired new spots, v2 took **1.72× Stock’s time** (1.57–1.88×),
**1.11× fixed nine’s** (1.05–1.17×) and **0.75× PDCFR+’s** (0.68–0.85×).
On the prior spots, v2 took 1.93× Stock’s time (1.82–2.06×).
These are geometric means of time ratios. The descriptive 95% intervals
resample whole board families 10,000 times. Eight workers shared a 64 GiB
M3 Max with other development work. Related boards and machine load limit
what these timings predict.

Adaptive v2 used about three times Stock’s learned storage, including padding
for the change history. Peak estimates including reports rose from
88.5 to 261.5 MiB on new spots and from 18.9 to 53.8 MiB on prior spots.

## Which equation ran?

At each hand and decision, let `r` be each action’s counterfactual value
minus the value of the played mix, `R` accumulated regret and `[ ]+` clipping
at zero. Start at round `t = 1` with zeros. Normalize
`[k R + r_previous / (1 + α)]+` to play, using equal probabilities if empty.
Set `b = t^1.5 / (500 + t^1.5)`.

- [Meng v1, Eq. 48](https://arxiv.org/html/2503.12770v1#A3) uses `k = b`,
  `R_next = [k R + r]+` and an α cap of 10. We used PDCFR+’s fifth-power average.
- [Meng v2, Eqs. 40–41](https://arxiv.org/html/2503.12770v2#A3) uses `k = 20b`,
  `R_next = [R + k r]+` and a cap of 9. Multiply the previous strategy sum by
  `((t−1)/t)^2.5` before adding the played mix weighted by own reach.
  Fixed nine holds α at 9 and omits the history.

Before each pass, α is the capped square root of the ratio of summed squared
changes in signed `r` to those in clipped `R` across actions and prior rounds.
We use zero for 0/0 and the cap for positive over zero. The local port updates
the out-of-position player first. The second player sees the updated strategy.
The earlier SAP trial used a constant one-third forecast, unscaled regret additions and
quadratic averaging. The [authors’ OpenSpiel script](https://github.com/menglinjian/AAAI-2026-APCFRPlus/blob/e14172b2b16e952ff1c61e98d458d4ad922e903b/run_openspiel.py)
runs APCFR+, SAPCFR+ and PCFR+. We implemented the appendix independently.

At round nine on a symmetric flop, switching suit sharing changed v1’s gap
by 1.874 percentage points, exceeding the 0.0005 tolerance. With sharing off,
reversing just the floating-point chance sum changed it by 0.251 points.
We ruled out v1 before timing and kept its failures. V2 passed at round nine.
Its sharing difference grew to 0.0027 points at round 35.

The planned [v0.24.0 release](https://github.com/wth-lg/WSolver/releases/tag/v0.24.0)
asset `WSolver-adaptive-study.zip` contains the protocol, amendment, raw
records and Rust replay instructions for the [study revision](https://github.com/wth-lg/WSolver/tree/cbd84764a86ee7930b0c110a595b2b72d3f47ecf).
