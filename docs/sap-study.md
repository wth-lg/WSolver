# Does a smaller CFR prediction help on the Mac?

**Start with Stock.** If you solve the same tree often, [compare DCFR+](compact-mac.md)
at the same gap target. On 24 new Hold’em spots, a one-third prediction took fewer
rounds than PCFR+ on 23. It never beat Stock on rounds and tied once. Compact
keeps its [nine methods](compact-experiment.md). The one-third rule runs only in
the research companion. The [adaptive trial](adaptive-study.md) measures
the cost of adjusting a prediction as regrets change.

## What changed?

The [poker-ai article](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
suggests reviewing alternative plays. The [Reddit advice](https://www.reddit.com/r/Poker_Theory/comments/1inpk8x/comment/p04s7zg/)
starts with a betting tree and suggests DCFR or CFR+. Neither establishes which
update reaches your target fastest or what a commercial solver uses. Fix the
[legal actions and deals](README.md#which-reddit-claims-hold-up) before comparing.

[Farina et al.](https://arxiv.org/html/2007.14358v2#A6.SSx2) describe a forecast
that can depend on current decisions farther down the tree. Here PCFR+, Half
and the trial reuse the last **local** regret. For each action, let `d` be its
counterfactual value minus the value of the mix just played. Update cumulative
regret to `R = max(0, R + d)`. Play next in proportion to `max(0, R + λd)`,
uniformly if all weights vanish. Only λ varies among these three methods.

- PCFR+ uses 1, Half uses ½ and our SAPCFR+ trial uses ⅓, following
  [Meng et al., §4.2, Eq. 14](https://arxiv.org/html/2503.12770v2#S4.SS2).
  As in [§5](https://arxiv.org/html/2503.12770v2#S5), updates alternate and
  averaging is quadratic. Compact weights each played policy by own reach and round squared.
- [Nguyen et al., §9.2](https://arxiv.org/html/2611.02521v1#S9.SS2) count the
  first crossing by either the last strategy or the HS30 average. DCFR+ led on
  their heads-up no-limit subgames. Here only the average qualifies.

## Rounds to target and elapsed milliseconds

We checked the patch on four earlier spots. For Stock, PCFR+ and Half,
all 12 before-and-after pairs matched exactly on rounds, expected values,
best-response gains, gap, stopping reason and estimated memory.

We ran seven methods on eight related flop, turn and river triples, then reran
36 [earlier spots](compact-mac.md) already known to us. The new set had
839 targets in 840 timed runs. PDCFR+ missed the four-second deadline once on
`nF7`. All 1,260 historical runs passed. No run stopped at the round limit
short of target.

| Method | New rounds | New ms | Historical rounds | Historical ms |
| --- | ---: | ---: | ---: | ---: |
| Stock | 175.90 | 49.886 | 151.68 | 26.171 |
| DCFR+ | 174.34 | 50.573 | 145.00 | 26.083 |
| DCFR | 187.64 | 52.203 | 154.15 | 26.469 |
| PCFR+ | 379.66 | 105.992 | 214.28 | 39.819 |
| PDCFR+ | 354.87 | 105.830 | 189.31 | 39.341 |
| Half | 299.44 | 83.645 | 173.64 | 33.125 |
| SAPCFR+ trial | 279.41 | 78.308 | 165.62 | 31.237 |

Each column gives the geometric mean of five-run spot medians after one warmup,
restricted to spots where all seven passed every time (23 new, 36 historical).
For the opening comparison only the two methods in each pair had to pass.
Across all 24 new spots the trial took 0.7415 times PCFR+’s time and 1.5714 times
Stock’s. On each street the trial took more rounds than Stock, falling short of
the planned 10% improvement.
On the 12 historical flops it took fewer rounds overall than Stock yet more time.

[Compact at the study revision](https://github.com/wth-lg/WSolver/tree/1e3a4dfcd5be86b22bd490df7fbbf38f87f4a9fd)
checked the [mean best-response gain](cfr-research.md#what-a-small-gap-tells-you)
at round one, every tenth round and the cap. Targets ranged from 0.01% to 0.15%
of the pot. Timing includes setup and reports with eight workers on a 64 GiB
M3 Max under development load. Shared load and related boards limit generalization.

The planned [v0.20.0 release](https://github.com/wth-lg/WSolver/releases/tag/v0.20.0)
asset `WSolver-SAP-study.zip` includes the inputs, traces, Rust checks and replay guide.
