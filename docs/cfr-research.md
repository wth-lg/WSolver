# Which CFR research helps you study a hand?

In [Flop lab](flop-lab.md), both players plan for two more cards.
The [three-street study](flop-methods.md) measured nine methods in
34 games. With a single raise HS-15 had the best median in both groups,
yet won just two of eight direct comparisons with DCFR+ on new flops.
DCFR+ remains the starting method. Double precision can change a close
frequency, even when the same method still gives the smallest gap.

In [Turn lab](turn-lab.md), the turn strategy must account for the river
without knowing the next card. The [two-street method comparison](turn-methods.md)
covers 2,160 fits. On 32 new checkdown games HS-15 had a lower median
gap than DCFR+ and a larger worst gap. DCFR+ remains the starting method.

**After a preflop call**, [try the flop](after-preflop.md) with four
folded players or with only two seats dealt. The [board comparisons](board-methods.md)
cover twelve updates across 5,886 fits. They separate a complete
two-player best response from an estimated change measured on fresh
deals. Keep each earlier strategy fixed. In particular, a later study
cannot certify that a preflop play was optimal.

**If you face another raise before the flop,** [compare six sampled
updates](preflop-focus.md). With the opening held fixed and 64 batches
per reply, the smallest measured benefit of changing the current action
came from Linear CFR in 60 of 60 cases. A fresh check of one move cannot
measure the full equilibrium gap. Watch for missing earlier strategies,
especially after several folds at a nine-seat table.

**When the big blind and button reach the turn after four earlier folds,**
[compare a river bet against a checkdown](two-streets.md). In this
[six-seat example](two-streets.csv) DCFR+ had the smallest measured gap
after 100 rounds on all nine tested turns with river betting. The earlier
choices stay fixed. The same hand bets nearly every time in one game
and mixes in the other.

**For heads-up play, start with Stock and compare on your own spot.** In a [nine-method Mac comparison](compact-experiment.md),
all three predictors reached the target sooner than Stock on a small river.
On a turn with raises, Stock took less time and used less memory for its tables.

**For the three-way examples, try PDCFR+ first.** In [243 local runs](three-way.md#why-there-are-nine-choices),
it met the target on six of nine small games. Stock met it on one. Here
the target measures the largest gain open to any one player against
the other two, with a fixed set of bets and no rake. On [nine rivers with
full ranges](three-way.md#which-method-finished-first-on-full-rivers),
PDCFR+, PCFR+ and Half each met all nine targets.

For a [river bet with or without raises](three-sizes.md#do-all-nine-methods-agree),
three methods also reached the tighter 0.025% target across both
four-game comparisons. PDCFR+ was fastest on this hand. All three
agreed on when the single-size choices were too close to separate.

A passing gain can hide different strategies. In the [accuracy lesson](three-methods.md),
the two methods both pass a 0.5% target while the same small bet with
pocket queens differs by **27.15 percentage points**. Follow the
[paired solves](../src/three/physical/methods.rs) and the [one-decision
substitution](../src/three/physical/methods/switch.rs) to check values
against both sets of opponents.

[Set an overall bet rate](opening-rate.md) to compare how the same methods
handle a constraint across many hands. In 362 timed solves with four
different rules and trees, all measured strategies met the requested
frequency to numerical precision. Only 262 met the requested gap.
[Inspect the misses](opening-rate.md#which-method-finished-first) and
[repeat the comparison](compare-cfr.md#compare-methods-at-one-rate).

[Standard and Mirror](opening-mirror.md#what-changes-inside-the-solver)
use different updates for the opening decision. On twelve new river
boards, Mirror met the target in 94 of 120 method and board combinations.
Standard met it in 16. On the suited flop every method met the target
with either update, and the median time ratio favored Standard.
[Inspect the 168 comparisons](opening-mirror.csv), including misses.

Take [queens facing a pot-sized bet](README.md#why-queens-sometimes-call). If two runs
disagree on how often to call, compare the values of calling and folding. Near a tie,
a big change in frequency can cost very little. For a raise where even the
highest-value action changes, [check a rare river in Study](compare-cfr.md#check-method-in-study).

A [paired Hold’em study](locked-suits.md#reproduce-the-measurements)
changes which suits can share a calculation. Compact tests every suit
map against the board, both exact weighted ranges and the final rules
on each hand. For a locked game, the trainer combines mapped chance
values in double precision before returning to its single-precision
tables. Fixing A♣ K♣ on Q♠ 9♠ 4♠ left a useful diamond–heart swap.
A second, different rule for A♦ K♦ removed it. The four-worker
single-hand case used 12.84 MiB with Stock and 18.97 MiB with PDCFR+
including reports. Stock also took fewer rounds here. The right choice
still depends on the input, accuracy target and cost of a round.

A [60-spot follow-up](sap-study.md) tests how much weight to give a prediction
and compares it with Stock and DCFR+. The [adaptive study](adaptive-study.md)
asks whether changing that weight as the solver learns saves time.
[Compare Stock and DCFR+ on twelve Ready cash games](cash-methods.md)
to see how the board and the pot changed which method finished sooner.
For changes that keep Stock's learning rules, see [CPU timings for heads-up
showdowns and three-player turns](speed.md).

For **Button & blinds**, [six rules on the same deals](late-cfr.md)
favored linear CFR. See which hands dropped out of practice when larger
batches cut training time and why these estimates differ from a heads-up gap.

For **Omaha**, [ten games on an M3 Max](omaha-methods.md) show where a
forecast helps. On the two-bet river, PDCFR+ met the goal in 96 rounds
and Stock needed 1,504. On the larger river with raises, Stock finished in
160 rounds and PDCFR+ needed 416. The exact Omaha trainer reuses the
action-value buffer, so the forecasts fit the same training budget.
For [a two-hand bluffing game](omaha-locks.md#reproduce-the-method-choice),
all nine rules met a 0.0001% target with both betting hands fixed.
Only PCFR+, PDCFR+ and Half met it when the bettor could adjust too.

## Why Study offers nine methods

Open **Tools → Solver lab → Compare methods → All 9 methods → Run all 9**.
Start by checking the rows for **Stock** and **DCFR+**.
For the two curves, return to [Two methods](local-tools.md#compare-training-methods).
Keep the same ranges, sizes, workers and gap target. Count missed deadlines
too. DCFR+ beat Stock on six of eight flops by median time ratio, yet
ran out of time once on a dry ace-high board.

[Two CPU experiments](cfr-screen.md) tested possible additions. Keeping more
negative regret after round 50 beat Stock on four of those eight flops.
Linear CFR reached the target on all four deals in its own test. On the
two flops it needed 270 rounds each, against Stock’s 120 and 150.
Both variants stayed experimental.

[WOP-CFR](#what-changes-after-500-rounds) needs 501 rounds before its
first measurement. A short solve could finish with no strategy to study.
Try [the long trial on Mac](local-tools.md#compare-one-hand-across-methods)
or [repeat the comparison in Terminal](compare-cfr.md#compare-a-delayed-average).
Changing the target in [a suited-flop example](local-tools.md#try-a-tighter-target)
brings the two shove frequencies much closer for one hand.
In [eight repeated Mac trials](long-cfr.md), WOP-CFR beat Stock’s median
time on two of the seven games where both always reached the target.

### Can I switch methods when I reopen a study?

Reopen a study with the method that trained it. To try a different method,
keep the same setup and [save a second study](local-tools.md#keep-the-method-with-the-study).
Here is why the choice matters. In our river example, PDCFR+ reached a
gap below 0.001% of the starting pot in 40 rounds. On the turn, six
other methods finished those rounds with a smaller gap than PDCFR+.
Half led at round 10 on that turn. DCFR+ led at 20 and 40.

| Method | River gap, 40 | Turn gap, 10 | Turn gap, 20 | Turn gap, 40 |
| --- | ---: | ---: | ---: | ---: |
| Stock | 0.757784% | 14.449226% | 4.308353% | 1.123624% |
| HS-15 | 1.096126% | 11.626646% | 4.019212% | 1.182796% |
| HS-30 | 2.887878% | 12.166525% | 4.634053% | 1.434755% |
| CFR+ | 0.747457% | 15.653020% | 6.710112% | 2.576344% |
| DCFR+ | 0.362779% | 15.617081% | 3.922324% | 0.995869% |
| DCFR | 0.936074% | 18.177570% | 5.445647% | 1.379870% |
| PCFR+ | 0.023789% | 12.851863% | 6.090884% | 2.377007% |
| PDCFR+ | 0.000263% | 15.318719% | 7.639338% | 2.132545% |
| Half | 0.016101% | 11.122558% | 5.298708% | 2.065569% |

The [Rust example](../examples/live_rounds.rs) uses [one exact pair of
queens](../examples/river.json) on the river and [two wider ranges](../examples/turn.json)
on the turn. The Mac lesson uses all six pairs of queens. Expect small
differences there. Both Rust games start with a 10 chip pot and 30
behind, request suit sharing and run without rake or locks. Set the
target to zero and keep the horizon at 40 from the start. To repeat
from the source folder with Rust installed, run both commands.

```sh
cargo run --locked --release --example live_rounds -- 1
cargo run --locked --release --example live_rounds -- 4
```

Each row saves at 10, drops the trainer and restores from memory.
We check both seats' values and best replies, the opening policy and
the reported combos after loading. Against an uninterrupted solve, we
compare gaps at 10, 20 and 40 and repeat the policy and value checks
at 40. All 432 restarts matched over 12 runs per thread setting.

On our M3 Max, Stock took a median 36.39 ms for a fresh 40 rounds on
the turn with one thread and 13.23 ms with four. The river has no new
cards to split across workers. Its corresponding times were 47.2 and
45.9 **microseconds**. The example reports wall time in microseconds.
Here are selected turn medians converted to milliseconds with four threads.

| Method | Setup and 1–10 | Encode | Restore | 11–40 | Fresh 1–40 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 3.99 | 1.21 | 2.04 | 9.84 | 13.23 |
| DCFR+ | 3.95 | 1.09 | 2.02 | 9.74 | 13.75 |
| PDCFR+ | 4.18 | 1.76 | 2.64 | 10.17 | 14.29 |

We alternated which thread count ran first, discarded the first run
per count for timing and took the median of the next 11 for each column.
Restore includes rebuilding the tree and remeasuring the strategy.
These times exclude disk I/O. Method order was fixed. First use and
machine load can affect the timings. These two short comparisons say
little about time to reach a target on a large flop.

#### What the file keeps

A strategy report suffices for practice. Continuing requires the history
behind that strategy. [OpenSpiel](https://github.com/google-deepmind/open_spiel/blob/master/open_spiel/algorithms/cfr.h)
stores regrets and accumulated policy separately. The [Rust postflop
solver](https://github.com/b-inary/postflop-solver/blob/main/src/solver.rs)
uses the iteration when weighting past data. WSolver keeps its own
discount rules, the absolute round and the [HS horizon](https://arxiv.org/abs/2404.09097).
Its [predictive methods](#what-does-compact-predict) also need a forecast
for the next update. Recovering it from a normalized action mix would
lose information.

On this turn, the six standard methods used **1,566,880 bytes** for
regrets and accumulated strategy. The three predictors used **2,350,320
bytes**, 50% more for those arrays. Total process memory also includes
the tree, card tables, reports and worker memory. The same-build stream
added 88 bytes in each example. A named Mac study also stores the recipe
and other file metadata. Keep the original app for older saves.

## What a small gap tells you

The [recorded-hand experiment](hand-methods.md) prices the same
call with ten methods. Seven reach 0.001% on sample #103. Their
estimates of a call differ by less than 0.004 bb while their calling
frequencies span 35 percentage points. Keep the method and opponent
paired when comparing losses. Another player’s average strategy can
change both the best reply and the value of taking it.

[Recent work on the last iterate](https://arxiv.org/abs/2611.36410)
analyzes a local convergence regime for scale-invariant predictive
regret matching in matrix games. A turn with hidden cards and several
decisions per player falls outside that model. WSolver keeps the
average strategy and measures a fresh best response against it.

[Try the same pocket eights twice](session-speed.md#check-a-close-choice).
With two raises allowed, the most frequent action is a call. The move
with the highest estimated EV changes from a raise to a call as the
model reaches a smaller gap. The menu stays fixed in that comparison.
Grading [several hands together](session-speed.md#how-much-work-fits)
changes how long you wait. Each solve still has to meet its own goal.

[Andrew Kuznetsov's poker-ai.org article](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
gives good study advice. Review the alternatives even when you won the hand. The copy
we read showed a November 26, 2024 publication date and a November 2026 update.
It promotes a commercial service. The research below cannot establish how private products
work, how reliably anyone can spot a bot or how much a player will win.

The article’s definition of regret can lead you astray. With queens, you see the bet
but can’t tell kings from threes. Those situations form one **information set**.
[Counterfactual regret minimization](https://proceedings.neurips.cc/paper_files/paper/2007/file/08d98638c6fcd194a4b1e6992063e944-Paper.pdf)
(CFR) compares each action with your current mix, weighting histories by chance and the
other player's strategy. Suppose a quarter of bets are bluffs. A call wins 20 big blinds (bb)
one time in four and loses 10 otherwise. That’s −2.5 bb on average, even if you happened
to catch the bluff.

Vanilla CFR adds up signed differences and plays in proportion to positive totals. If
none are positive, it uses equal probabilities. The **average** weights each round by
your own probability of reaching this decision. Some methods also favor later rounds.
In finite two-player zero-sum games with perfect recall, vanishing average regret for both
players drives the average profile toward equilibrium. The [latest mix can still oscillate](https://proceedings.iclr.cc/paper_files/paper/2025/file/7c20cba1f6aeeb219f9f9cbdde5c7382-Paper-Conference.pdf).
In rake-free heads-up Study, net payoffs sum to the starting pot. Subtract half the pot
from each payoff to get the same decisions in a zero-sum game.

A [best response](https://ijcai.org/proceedings/2011/54) holds the other strategy fixed and
chooses the best legal continuation at each information set. It must weigh both possible
hands before choosing whether to call. Subtract the seat's current expected value (EV)
from its best-response EV. Repeat for the other seat. Their gains sum to **NashConv**.
[Compact's gap](../src/postflop/train.rs) is their mean as a percentage of the starting pot.
In a 10 bb pot, gains of 0.02 and 0 bb give a gap of 0.1%. One seat gains twice the mean.

Only the chosen bets, deals and payoffs count. [Locks](../src/postflop/train/walk.rs) bind
the best response too. A bad forced call can therefore coexist with a tiny gap.
With variable rake or more players, CFR loses its general equilibrium guarantee.
Check each seat's gain against the others' fixed strategies. Each gain bounds what that
seat can earn by changing strategy alone in that game. [General-sum research](https://arxiv.org/abs/2610.29300v1)
explains why ordinary regret totals alone can mislead.

## What changes between methods?

The [Reddit comment](https://www.reddit.com/r/Poker_Theory/comments/1inpk8x/comment/p04s7zg/)
gets the sequence right. Define the tree, then train on it. Michael Bowling coauthored the
original CFR paper at Alberta. [Noam Brown worked on Libratus at Carnegie Mellon](https://noambrown.com/).
Dense tables can indeed fill memory. [Pruning](https://papers.nips.cc/paper_files/paper/2015/file/c54e7837e0cd0ced286cb5995327d1ab-Paper.pdf)
needs a bound on when an action could recover. See the [earlier audit](README.md#which-reddit-claims-hold-up)
for suit symmetry, languages and the limits of claims about industry adoption.

A full-width pass covers every action and legal deal in the modeled tree, possibly sharing
equivalent suits. **Simultaneous** updates use the same starting strategies for both seats.
**Alternating** updates let the second seat see the first seat's new policy. One full round
updates each seat once. [Burch, Moravčík and Schmid](https://arxiv.org/abs/1810.11542)
repaired a proof for alternating CFR+. Changing the timing requires care.

- [CFR+](https://poker.cs.ualberta.ca/publications/2015-ijcai-cfrplus.pdf) floors each
  accumulated regret at zero after the update. Cepheus essentially solved heads-up **limit**
  Hold'em with CFR+ and compression.
- [Discounted CFR](https://arxiv.org/pdf/1809.04040) (DCFR) keeps signed regrets. Separate
  exponents control how much positive regret, negative regret and strategy history survive.
  Brown and Sandholm found (1.5, 0, 2) effective across games.
- [DCFR+ and PDCFR+](https://arxiv.org/html/2404.13891v2#S2.T1) discount prior regret, add
  the observed difference and clip at zero. PDCFR+ also discounts the base for the next
  prediction. Xu and colleagues tested regret and averaging exponents of (1.5, 4) for
  DCFR+ and (2.3, 5) for PDCFR+.
- **Predictive CFR+** (PCFR+) uses a forecast to guide the next choice. In the
  [sequence-form approach of Farina and colleagues](https://arxiv.org/html/2007.14358v2#A6.SSx2),
  local forecasts combine last round’s losses on action sequences with this round’s choices
  further down the tree. [GTOpen](https://github.com/MatthewPDingle/GTOpen/blob/a64e17d9347f6d02fdba674fa7416d14b733e359/crates/solver/src/cfr.rs#L26-L29) reuses each decision’s last immediate regret.
  These forecasts can differ. [Half-prediction](https://arxiv.org/html/2611.02521v1#A2.SS3) gives the local signal half weight.

These updates need no opponent history or network training. Compare strategies separately.
Blending action percentages at a decision ignores how often each strategy reaches it.

In [WSolver 0.11.0](https://github.com/wth-lg/WSolver/blob/1e060d8768653b2090b07729a9c90f7d6b57103b/src/postflop/update.rs),
Compact uses alternating signed DCFR. **Stock** uses (1.5, 0, 3). For **HS-15** and **HS-30**,
let `u` be round `t`, starting at one, divided by the planned limit. The exponents
are `1 + 3u`, `−1 − 2u` and `15 − 5u` or `30 − 5u`. A higher averaging exponent `γ` gives
old rounds less weight. Changing the limit changes early HS rounds. Stock, HS-15 and
HS-30 multiply old strategy sums by `(t/(t+1))^γ` before adding the policy the seat played,
weighted by its own reach.

### Why implementation details matter

A fresh [OpenSpiel CFR+ solver](https://github.com/google-deepmind/open_spiel/blob/d7c4fc2dac825cb34b50131042a151b43c12edc5/open_spiel/algorithms/cfr.h#L341-L347)
uses linear averaging. [native-solver](https://github.com/N-K-Kota/native-solver/blob/50c52c4d1190c5fe70171962d6b7b5efe94d1530/src/solver/discount.rs#L75-L99)
uses uniform averaging for CFR+ and tests the regret sign **after** addition for DCFR.

For 0.12.0, the [Rust solver](https://github.com/wth-lg/WSolver/blob/9f536e7c7d323660a4f580f15dffe3f8387b02fa/src/postflop/update.rs#L80-L115) adds three methods that count **completed** rounds, `n = t − 1`.
Before adding the new sample, `CfrPlus` scales old strategy sums by `n/t`, `DcfrPlus` by
`(n/t)^4` and reference `Dcfr` by `(n/t)^2`. The [turn example](https://github.com/wth-lg/WSolver/blob/9f536e7c7d323660a4f580f15dffe3f8387b02fa/examples/cfr_methods.rs) compares all six methods.
Choose one in [Compact Study](local-tools.md#choose-a-study-solver) or run two in
[Solver lab](local-tools.md#compare-training-methods).

For DCFR+, WSolver follows [Xu et al., Table 1](https://arxiv.org/html/2404.13891v2#S2.T1) and keeps `n^1.5 / (n^1.5 + 1)` of old regret.
The [authors’ Python code](https://github.com/rpSebastian/PDCFRPlus/blob/d81089530a2a14dc3318984c828393ebcea139ee/pdcfrplus/cfr/dcfr_plus.py#L10) uses `n^1.5 + 1.5` in the denominator. At the start of round
two, WSolver keeps 50% and that code keeps 40%.

### What does Compact predict?

Run [`compare-cfr`](compare-cfr.md) with `--predictive` to add three local rules.
With queens facing a bet, the forecast asks whether calling will again do
better or worse than your current mix on the next training pass. It uses the
last counterfactual regret at this decision. It never predicts the bettor’s cards.

[Compact updates](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/update.rs#L193-L239)
two separate scores for each action. Start both at zero. In round `t` (starting
at 1), let `n = t − 1` count completed rounds and `r` be the action’s
counterfactual value minus the value of the mix just played.

1. Update observed regret to `R′ = max(0, k(n) R + r)`.
2. Forecast the next score with `P′ = max(0, k(t) R′ + λ r)`. Use these
   scores in proportion to their size, or play uniformly if all are zero,
   then apply locks. The extra signal stays out of the observed total.

[The out-of-position player updates first](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/train.rs#L447-L491).
The second player sees the first player’s new mix. Each player averages the
strategies they actually played, weighted by the chance their own choices
would bring them here. Scaling the old sum by `(n/t)^γ` before each addition
gives round `t` relative weight `t^γ`.

| [Local rule](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/update.rs#L157-L182) | Keep factor `k(s)` | Signal `λ` | Average exponent `γ` | When to try it |
| --- | --- | ---: | ---: | --- |
| PCFR+ | 1 | 1 | 2 | Start here to try a full forecast without discounting past regret. |
| PDCFR+ | `s^2.3 / (s^2.3 + 1)` | 1 | 5 | Try [Xu’s settings](https://arxiv.org/html/2404.13891v2#S5.SS2) to give recent play more weight. |
| Half | 1 | 0.5 | 2 | Compare with PCFR+ to isolate a weaker forecast. |

Half is experimental. It keeps PCFR+’s quadratic average of played policies.
[Nguyen and colleagues](https://arxiv.org/html/2611.02521v1#A2.SS3) instead
track uniform and HS30 averages after both seats update. Their stopping
comparison below also considers the last strategy.

[Learned state](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/update.rs#L129-L143)
costs 8 bytes per stored hand-action cell for the six standard methods
(two `f32` values for regret and the strategy sum). Predictors use 12 bytes.
The CLI includes the third array in `payload_bytes` and reports it separately
as `prediction_bytes`. The [trainer’s memory check](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/train.rs#L298-L345)
includes the tree template and working buffers. [GTOpen’s PCFR+](https://github.com/MatthewPDingle/GTOpen/blob/a64e17d9347f6d02fdba674fa7416d14b733e359/crates/solver/src/cfr.rs#L423-L438)
also allocates prediction storage on demand.

### What changes after 500 rounds?

The [long comparison](compare-cfr.md#compare-a-delayed-average) adds
[Warm-started Optimistic Predictive CFR](https://arxiv.org/html/2602.16928v3#S4.SS3.SSS2).
The delay is only one part of the rule. The [Rust update](../src/postflop/update/wop.rs)
also discounts signed regret, reduces its optimism over time and gives
more weight to actions with high projected scores.

Use round `t = 1, 2, …`, with the paper’s zero-based index `n = t − 1`.
Let `d(x)` be `t^1.5 / (1 + t^1.5)` for nonnegative `x`, and
`1 / (1 + t^0.1)` otherwise. All three arrays start at zero.

1. Play the policy obtained by normalizing the last projected scores.
   Use a uniform mix for a zero total and apply any locks. Compute each
   action’s instantaneous counterfactual regret `r` against this mix.
2. Keep signed regret `R′ = d(R) × R + r`. Form the next score as
   `max(0, d(R′) × R′ + 100 / (100 + n) × r)^1.5`. Check the sign
   again after adding `r`. It may have flipped.
3. Starting at round 501, add `t² × own reach × played probability`
   to each strategy sum. Normalize those sums per hand for the measured
   profile. The first observation receives weight 251,001 at unit reach.

[Li et al., Listings 1 and 5](https://arxiv.org/html/2602.16928v3#S7.SS2.SSS2)
specify the order and weighting. Compact updates the first player, then
the second against the first player’s new strategy. It visits the full
chance tree. As with the other predictors, budget an additional four
bytes per stored hand-action. A published result in a different game
doesn’t give a time or accuracy guarantee on this tree.

## What the experiments measured

**Discounting on poker trees.** [Hang Xu and colleagues, IJCAI 2024](https://ijcai.org/proceedings/2024/583)
found PDCFR+ strong on Kuhn poker and DCFR+ fastest on their two heads-up no-limit Hold'em
(HUNL) river subgames. [Figure 2](https://arxiv.org/html/2404.13891v2#S5.F2) tracks
exploitability over 20,000 alternating rounds. It gives no Mac timing.

[Zhang, McAleer and Sandholm, AAAI 2026](https://naifeng.github.io/assets/pdf/AAAI_2026_HS.pdf)
tested schedules on an Apple M2, one deterministic run per case, typically 1,000 alternating
rounds. The [HUNL plots](https://arxiv.org/html/2404.09097v2#S4) favor scheduled DCFR
over a learned discount controller. Only DCFR variants appear in those plots. The
[weighted-average proofs](https://arxiv.org/html/2404.09097v2#S3) assume simultaneous updates.

**Half-prediction on CPU.** [Nguyen and colleagues, November 2026 preprint](https://arxiv.org/html/2611.02521v1#S9.SS2)
compared six alternating methods across 15 games. In [Table 1](https://arxiv.org/html/2611.02521v1#S9.T1)
half-prediction (Alt-HPCFR+) placed first by time in 14 of 33 qualifying game and target pairs,
including three ties. At least three methods had to reach the target. The authors report
**DCFR+ fastest on HUNL subgames 2, 3 and 4**. Their half-prediction proof covers
zero-sum matrix games. The poker results are experiments.

[Appendix B.3](https://arxiv.org/html/2611.02521v1#A2.SS3) specifies one run per game and method
on one native thread of an Apple M5 Pro, using 64-bit floats and a public tree for HUNL.
All methods tracked uniform and HS30 averages after both updates. The first saved crossing
by **either** the last strategy or the HS30 average counted, even if the gap rose again.
Learner time includes both averages. Figure 5 adds setup and evaluation. Both clocks
exclude tree preparation. Check game IDs too. [Zhang's endgame 4](https://arxiv.org/html/2404.09097v2#A3.T1)
corresponds to Libratus subgame 2.

**How fresh should a strategy be?** [Li and Huang's October 2026 preprint](https://arxiv.org/abs/2610.21970)
tests whether seeing a new opponent strategy is enough to explain
alternation's behavior. On the games they examine, putting that signal
in a temporary prediction can give different play from adding it to the
regret state. Using stale information can also matter. Their analysis
of alternating regret matching plus does not predict a particular speed
gain for Stock in poker.

We [timed both orders locally](speed.md#what-changes-in-an-omaha-solve)
with two implementations of the same updates. Reusing a strategy while
its regrets stay unchanged saved work. A comparison across 2,784 chip
and regular-prize solves matched all 4,537,392 final action probabilities
and the reported action values. The comparison covered six schedules
and 816 resumptions after a best-reply check in alternating runs. The
prize checks measure implementation agreement. Prize games with other
players at the table can be general-sum, so a small measured gap does
not establish convergence of the method.

**Hardware and order.** [Li and Huang, September 2026 preprint](https://arxiv.org/html/2609.11923v1#S7.T6)
compared four rules on eight Xeon CPU threads. After 1,000 rounds on their HUNL-style
turn and river trees, DCFR had the lowest alternating gaps and PCFR+ the lowest simultaneous
gaps. Those trees were smaller than the Libratus benchmarks above. The headline 80×
comes from [Kuhn poker](https://arxiv.org/html/2609.11923v1#S7.T3) on an NVIDIA A100. CUDA graph replay took 0.113 ms per round
versus 9.057 ms for Kim’s GPU implementation. Single-threaded LiteEFG took 0.008 ms on CPU
using vanilla CFR, while the graph ran CFR+. This measures time per round across different updates.
The [steady-state GPU clock](https://arxiv.org/html/2609.11923v1#S10) excludes warmup, tree construction, graph capture and gap checks.
Batching work on a fixed tree is worth testing on a CPU.

### Why keep the same learning rule when speeding up a solve?

**All Compact methods share the same hand evaluator.** In a
[reference Rust implementation](https://github.com/b-inary/postflop-solver/blob/main/src/game/evaluation.rs),
the terminal evaluator has separate paths for folds and showdowns.
Our [paired river prices](speed.md#one-pass-for-river-folds-and-calls) reuse a
calculation shared by two leaves. This saved about 5% of the total Stock
solve time on two held-out flops. It leaves the average strategy, target
check and sequence of regret updates intact. Compare methods on **your**
game before deciding which one to use.

Recent papers suggest other ways to save work. Their assumptions affect
which results you can expect to see in Solver lab.

- **Predict the next update.** [Sullins and Kash](https://arxiv.org/html/2610.19016v1)
  analyze IR-PCFR+ using previous utilities. Their extensive-form result
  assumes an equilibrium with full reach. Each player's own earlier
  actions must leave a positive chance of reaching each of their decisions.
  A branch nobody plays can break that assumption. We still measure how
  much either player could gain against the returned profile.
- **Wait before averaging.** [Li and colleagues, Listing 5](https://arxiv.org/html/2602.16928v3)
  start collecting the WOP-CFR average after 500 iterations. Both
  held-out Stock solves finished in under 200. Running the listing with
  our 300-round cap would leave the average empty. A test of that method
  needs a budget that covers its warm-up. [Compare that cost](compare-cfr.md#compare-a-delayed-average)
  in a separate trial.
- **Sample different cards.** [Correlated chance sampling](https://arxiv.org/abs/2607.27035)
  changes how Monte Carlo CFR draws chance outcomes. The authors report
  improvements on Kuhn and Leduc poker. Compact already traverses every
  legal runout in these tests. A sampled solver needs a separate comparison
  across multiple seeds at the same time budget.
- **Parallelize the leaves.** [Parallel CFR](https://arxiv.org/abs/2605.19928)
  uses batched neural evaluations on an NVIDIA GPU at a depth limit.
  The CPU measurements here include actual river showdowns and two best
  responses. A comparison using predicted leaf values would also need to
  check those predictions against complete continuations.

### What the three-way river taught us

The [nine full rivers](three-way.md#which-method-finished-first-on-full-rivers)
hold ranges, stacks, allowed bets and check intervals fixed. A paired
board and a five-card straight can favor different methods. For a new
river, start with PDCFR+ and use `three-study FILE --compare` to see if
PCFR+ or Half reaches the chosen target sooner. Inspect the gain before
comparing times. A solver stopped by a round limit can finish quickly
without reaching its target.

Three engineering decisions affect that comparison.

- **Represent the game once.** [Kim and Sandholm](https://arxiv.org/abs/2605.14277)
  show how to organize several tabular CFR variants as parallel
  linear algebra. WSolver shares the public betting tree, reach
  calculation and payoff code. Its [CPU implementation](../src/three/physical/sweep/river.rs)
  partitions independent actions and restores the original addition
  order before updating regrets. No GPU timing from the paper is used
  as a prediction for this Mac.
- **Keep both ways to price hands.** The [hand scan](three-way.md#how-nearly-a-billion-deals-fit-on-a-mac)
  includes blockers between the two opponents. Small games can reuse
  a stored ordering for every legal deal. The [selector](../src/three/physical/adaptive.rs)
  compares the memory estimates and then the visit counts. When both
  fit, it favors scans at 25 or more dense visits per hand visit.
  That threshold came from [paired runs](../examples/three_tables.rs)
  on this Mac. A small change in hardware, ranges or bet sizes can change
  the crossover. Use `cargo run --locked --release --example three_tables -- 3`
  to measure on another machine.
- **Price the returned policy.** [Deep predictive discounted CFR](https://arxiv.org/abs/2511.08174)
  estimates updates from samples with learned functions. That is a
  promising option when public histories exceed available memory.
  The full river fits exact tabular storage, so all nine methods use
  the same game and the same exhaustive best-reply calculation. A
  learned value function would need a separate check against held-out
  trees, including positions reached rarely or never during training.

## Dealing six full ranges

In [Defend BB](local-tools.md#defend-the-big-blind), every seat can hold
every pair of distinct cards with equal weight before the betting starts.
That lets us draw five board cards and twelve private cards from one deck
without replacement. Every legal ordered deal has the same probability.
After ignoring the order inside each hand and the board, every legal
allocation has the same number of orderings. This gives the same law as
drawing uniform hands independently and rejecting conflicts. Keep the
weighted sampler for restricted ranges. Uniform draws would change that
game.

The training rule stays [chance-sampled CFR](https://proceedings.neurips.cc/paper/2009/hash/00411460f7c92d2124a67ea0f4cb5f85-Abstract.html)
with [linear weighting](https://arxiv.org/abs/1809.04040). Every nonempty
batch freezes one profile, computes mean regret changes over the deals
and updates the average using each player's own reach. Batch 15 gets
15 times the weight of batch 1. We still draw separate proposals. The
correlated sampling technique discussed above changes the relationship
between proposals.

### What got faster?

On an Apple M3 Max with four workers, each measured run drew and ranked
six batches of 65,536 proposals, seed 42. The table shows valid deals
per second. We alternated order, dropped one warm-up pair and took the
median of eleven runs per method. These timings exclude training.

| Seats | Reject conflicts | Deal without replacement |
| --- | ---: | ---: |
| 2 | 17.66 million | 37.12 million |
| 6 | 6.22 million | 18.98 million |
| 9 | 1.17 million | 8.19 million |

For the six-seat exercise, twelve training batches of 32,768 proposals
produced 112,248 valid deals with rejection and 393,216 with the full
deck. The additional valid deals cost time to traverse. One local run
took **158 ms** with rejection and **386 ms** without it. Only the latter
gave enough training observations to offer any hands under the practice
limits at this decision.

With **Separate suits**, the lesson uses fifteen batches, or **491,520 deals**. Training took
**480 ms** in one run. Another **112 ms** priced all 1,326 hands on
1,048,576 new deals, skipping 20 million proposals after training to
keep the evaluation interval separate. The solver weights each deal
by the probability of the five earlier moves, including the folds. It
compares calling and folding on the same board and hidden cards.

The call advantage for **451 of 1,326** combinations was within two
paired standard errors of zero. With many hands, some estimates can
look decisive by chance. This calculation measures fresh-deal noise
for a fixed strategy and excludes uncertainty from learning the strategy.
More fresh deals alone cannot fix a poorly trained decision or certify
an equilibrium for six players.

### What changes when suits share a strategy?

In this exercise, swapping diamonds and spades everywhere in a deal
preserves the betting history, blockers, hand rankings, side pots and
payoffs. Every relabeling of the four suits has that property. There
are 24 relabelings and just **169** distinct starting classes. See
[Waugh on hand isomorphism](https://cdn.aaai.org/ocs/ws/ws0977/7042-30528-1-PB.pdf)
and [Gilpin and Sandholm on lossless abstraction under their ordered-game assumptions](https://www.cs.cmu.edu/~gilpin/papers/extensive.JACM.pdf).

The [Rust trainer](../src/table/sampled.rs) starts with a strategy
that treats all members of a class alike. Under such a strategy all
24 versions of a deal contribute the same regret changes at the
corresponding hands. Averaging the relabelings divides each contribution
by the size of its class. Omitting that fixed positive divisor preserves
regret matching and the normalized average strategy. The trainer can
therefore pool the updates while traversing each physical deal once.
Only the cards actually drawn get credit in the observation counts.
A policy can learn from another combination while a specific pair of
cards still lacks enough data for practice.

For two-, three- and six-seat examples, a separate traversal that
explicitly applied the permutations matched all **371,280** action
probabilities within **4 × 10⁻¹⁵**. The argument relies on the complete
deck, uniform initial ranges and no decisions after the board appears.
A fixed board, suit-specific weights, dead cards or asymmetric locks
require another symmetry check. The option applies to Defend BB. The
separate-suits trainer and weighted-range API remain available.

### Compare the two fits

Run both commands from the source folder. The second adds the lesson's
seat breakdown for seed 42.

```sh
cargo run --release --locked --example compare_preflop
cargo run --release --locked --example compare_preflop -- --by-class
```

Both runs use four workers, fifteen batches of 32,768 deals, 100 bb
stacks, a 2.5 bb open, no limps or re-raises, no rake and a check-down.
Seed 41 warms up both methods. Seeds 42–49 use the same deals for both
methods with alternating run order. Each entry below averages eight
runs except for the timing medians and frequency shifts. The shifts
average absolute differences across the 28 pairs of seeds and all
1,326 big blind hands facing the button open and no callers.

| Measure | Separate suits | Shared suits |
| --- | ---: | ---: |
| Heads-up half NashConv, bb per deal | 0.0097605 | 0.0040199 |
| Heads-up call frequency shift, percentage points | 3.15 | 0.33 |
| Six-seat call frequency shift, percentage points | 21.84 | 10.54 |
| Six-seat change with exact-hand fit, bb per player | +0.0012413 | −0.0593811 |
| Six-seat change with class fit, bb per player | +0.0625318 | +0.0001850 |
| Heads-up median training time, M3 Max | 23.79 ms | 22.53 ms |
| Six-seat median training time, M3 Max | 469.47 ms | 432.83 ms |

**Heads-up.** The example computes both best replies, averaging the
two possible improvements. It integrates 1,624,350 compatible ordered
pairs of hands and all 1,712,304 boards per pair via the equity table.
It sums over the unseen hand before choosing an action. The shared
minus separate difference was −0.0057406 bb with paired SE 0.0001187
across seeds. This result is exact for the measured policies in the
small menu. The timing rows are one local comparison at equal deal
counts and exclude evaluation.

**Six seats.** For each seat, freeze the other five policies. Fit one
alternative on 131,072 additional deals. The exact-hand fit chooses
separately for each combination. The class fit sums counterfactual
payoffs before selecting one action per starting class at each decision.
It can apply to either training method. The opponents retain their
actual suit choices and the test uses the actual cards. With no fit
support the player keeps the trained strategy. A fit count is a count
of deals with positive opponent reach. Their weights can be very uneven.

Score both the new and original plan on the same 262,144 subsequent
deals. Average the signed changes over seats and seeds. The class fit
found a larger weakness in separate training. Its shared minus separate
difference was −0.0623469 bb, paired SE 0.0004352 across seeds. In the
app, **Paired SE** instead uses within-deal differences for one seat in
one test. A negative change means the fitted plan did worse. Neither
test gives an upper bound on a player's possible gain. Selecting the
better fit on the test deals would bias the result.

**Practice.** Pooling the measured returns and paired moments across
equivalent combinations gave 33 close calls among the 169 groups. Of
1,321 eligible hands, 440 switched between close and clear compared
with the exact sample, and three switched directly from one clear lead
to the other. The two-error rule can mislead on a small sample. Use the
[worked example](local-tools.md#check-a-six-seat-strategy) to see the
underlying counts and the difference between frequency and value.

## Six players and five limps

The default [Limp pots](overlimps.md) lesson is a **cash checkdown**.
Its 1,360 public
nodes include 664 decisions. A player can call, then face a raise later
in the round. A lookup by seat or pot alone loses that distinction.
[GTO Wizard's custom preflop update](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/)
motivated the five-call example. Its broader game settings and betting
after the flop are outside this experiment.

The [poker AI article](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
gives a useful history. Choosing a rule also requires specifying the
sample distribution, update order, averaging and comparison budget.
Here each batch freezes one profile. Every training deal has six pairs
of private cards and one common board. The traversal accumulates regret
with opponent reach and weights the reported strategy by the acting
player's own reach. A previous limp therefore affects the average when
a raise comes back around. Even a folded player blocks cards.

The [linear and discounted schedules](https://arxiv.org/abs/1809.04040),
[regret matching plus](https://arxiv.org/abs/1407.5042) and
[discounted CFR+ study](https://arxiv.org/abs/2404.13891) motivate the
six rules. These are simultaneous sampled updates. Clipping and discount
apply once after each batch. Linear weights both regret and strategy
by the batch number. DCFR uses 1.5, 0 and 2 for positive regrets,
negative regrets and averaging. DCFR+ clips negative regrets and uses
averaging power 4. [The matched comparison](overlimps.md#compare-cfr-methods)
supports keeping Linear at this budget. It does not settle which method
to use in a different game.

### Where the speed comes from

The learner shares a strategy across suits in these unrestricted
preflop classes and tracks which physical combinations actually
contributed. Split-pot payouts use the eligible seats and their
showdown ranks. The solver reuses these results at terminals instead
of pricing a side pot at every visit. This opening model excludes
side pots. Parallel lanes reduce their changes in a fixed order.

[Partial pruning](https://www.cs.cmu.edu/~sandholm/www/regret-basedPruning.nips15.withAppendix.pdf)
saves work without dropping a legal move based on the sign of regret.
If Alice plays an action with zero probability, her opponents'
regret updates below it have zero weight. Alice still needs the value
of that action. Continue for her alone. If a second player then takes
a zero-probability action, everyone has a zero factor from someone
else. Skip that path for this deal. All actions remain available next
batch.

On the M3 Max this reduced median training time from 232 to 218 ms
over 11 interleaved pairs with eight workers and 120 batches of 4,096
deals. Across five worker and schedule configurations, 34 of 35 pairs
were faster. The reported profiles agreed. The ordinary, more general
table solver keeps its original allocation and work limits.

### What if one hand rarely appears?

After five calls, weighting uniformly dealt hands by every prior action
can leave very little information. For each seat, let *r* be the
product of that seat's earlier action probabilities for each possible
hand. Focused sampling proposes hands in proportion to *r*. It rounds
each weight up to a positive multiple of 2⁻²⁴. On any card collision
the entire proposed tuple contributes zero. After a legal tuple, deal
the board from the remaining deck.

For a returning player we mix *r* equally with its mean over the 1,326
physical hands before rounding. This gives a uniform component to
the proposal, following the idea of
[defensive mixtures](https://doi.org/10.1080/00401706.1995.10484303).
Pairs, suited hands and offsuit hands have different numbers of
combinations. Averaging over 169 classes would set the wrong mixing
proportions.

If *q* denotes the rounded weights, use the product of *r/q* over all
six seats for each accepted deal. This ratio uses the original *r*,
including earlier folds. Prices divide the sum of weighted returns by
the sum of weights. To estimate line probability, sum the weights over
accepted deals, divide by **attempts**, then multiply by the product
of the six ticket totals divided by the number of legal ordered hand
tuples. See [Owen on importance sampling](https://artowen.su.domains/mc/Ch-var-is.pdf).
The correction affects estimates only. It adds no training observations.

A [six-player strategy check](overlimps.md#compare-cfr-methods) fits one
alternative per seat and tests each separately. A small measured gain
does not establish a best-response bound. In particular, a more
profitable action against a fixed profile is no proof that replacing
that branch improves play throughout the game. See the
[multiplayer CFR analysis](https://arxiv.org/abs/1305.0034) and
[Li and Huang's conditional result for multiplayer resolving](https://arxiv.org/abs/2611.25981).

## Extra training at one decision

[Train here](retraining.md) keeps the probabilities of the moves that
led to a six-player decision. All players can learn again from there.
The new regret and average tables start empty. We use the opening
strategy to weight the private hands. Initializing regrets from a strategy
would need a separate [warm start](https://www.cs.cmu.edu/~sandholm/warmStart.aaai16.withAppendixAndTypoFix.pdf).

### Training weights

As in [sampled regret minimization](https://poker.cs.ualberta.ca/publications/AAAI12-generalmccfr.pdf),
the sampling rule matters. For every player who might act again we
mix in **one eighth** uniform hands before rounding to tickets. Others
keep the focused proposal. Reject the entire deal on a collision.
Initialize each player's reach with their own *r/q*, including folds.
To update a player, multiply the reaches of the **other** players,
including their later actions. Divide batch sums by the number of
attempts. The contribution of a rejected deal is zero.

Why can we omit one ticket correction here? For a given hand class,
that player's ticket weight is constant across actions, suits and
batches. Scaling a whole regret row by that positive constant leaves
regret matching unchanged. This also holds under clipping and the
sign-dependent discounts we use. Average the strategies using the
player's own probability of reaching each decision from the selected
point. A player with zero chance of having taken an earlier action
can still learn how they would respond with that hand. Check the
original range before interpreting an off-path response.

### What the test measures

The opening uses attempts 0 through 491,519. Extra training starts at
2,200,000 and runs 60 batches. At five calls each batch makes 32,768
attempts. Skip 400,000 after training and price the two strategies on
the same 1,048,576 new attempts. Earlier decisions can have many more
possible replies, so the [preset](../src/table/sampled/six/study.rs)
reduces these budgets. The [separate test](../src/table/sampled/six/challenge.rs)
starts at 50,000,000 for this lesson and spends twice as many attempts
on fitting as on scoring. The two strategies share each interval.

Fit one alternative for each seat against the other five players for
each strategy. Keep the original move distribution in rows with no
fit evidence for that strategy. On fresh cards, weight by *all six*
earlier reaches divided by their tickets, even for the player changing
plans. Only the later decisions can change. Compute the paired error
from the within-deal difference in the two gains. This measures fresh
card noise conditional on those particular fits and training runs.

A [two-player resolving guarantee](https://arxiv.org/abs/1705.02955)
does not carry over to this six-player trial. Even in a constant-sum
game, the [Li and Huang preprint](https://arxiv.org/abs/2611.25981)
needs bounds on unrealized promised value, local solution error and
opponents' gains relative to promised values. The
[authors' code](https://github.com/lbn187/MultiPlayerSolver) illustrates
their certificate. WSolver measures changes against specific fitted
alternatives. The [one-call example](retraining.md#when-extra-training-exposes-a-problem)
shows why the app preserves the original play.

## How many updates for two raise sizes?

Allowing a second amount expands the [six-seat example](raise-sizes.md)
from 1,360 to 2,626 public nodes and from 664 to 1,266 decisions.
Changing the sizes can change the information a bet conveys. Testing
one size against another within a strategy answers a different question
from dropping one and training the players again. See
[Hawkin, Holte and Szafron on sizing](https://poker.cs.ualberta.ca/publications/AAAI12-betsizing.pdf)
and a [Rust action tree](https://github.com/b-inary/postflop-solver/blob/main/src/action_tree.rs)
for another implementation of discrete choices. WSolver prices supplied
amounts. It does not optimize a continuous bet size.

Two pilots covered 120 and 160 runs. The [confirmation study](raise-sizes.csv)
used four new seeds, two menus and six update rules. For each of these
48 groups, compare four schedules the Mac can run within the work limit.
The strategy stays fixed during each batch of deals. All schedules end
at proposal 335,872 and use the same later cards to fit one alternative
per seat (262,144 deals) and score it separately (65,536 deals). Shorter
runs use the last part of the training stream. These schedules differ
in both training volume and update count.

| Updates | Deals per update | Total deals | Median largest gain | Cases with any missing training rows |
| ---: | ---: | ---: | ---: | ---: |
| 16 | 20,992 | 335,872 | 0.08397 | 0 |
| 20 | 16,384 | 327,680 | 0.08103 | 0 |
| 40 | 7,168 | 286,720 | 0.08222 | 0 |
| 120 | 1,280 | 153,600 | 0.12281 | 16 |

Smaller gains mean the fitted alternatives found less room to improve.
The 16-update schedule had the smaller largest gain in 48 of 48 pairs
against 120 updates, 35 against 40 and 27 against 20. Twenty updates had
a slightly smaller overall median. We chose 16 for coverage. The minimum
support for any class after five calls was 43 deals at 16 updates and
32 at 20. For the first caller facing the larger raise, the minima
were 42 and 29. Even the selected schedule needs low-support warnings.

| Rule at 16 updates | Median largest gain | Median mean positive gain |
| --- | ---: | ---: |
| Linear CFR | 0.05512 | 0.03526 |
| Classic CFR | 0.07597 | 0.06343 |
| CFR+ | 0.09840 | 0.06393 |
| Linear CFR+ | 0.13666 | 0.08776 |
| DCFR | 0.07920 | 0.04663 |
| DCFR+ | 0.09303 | 0.06127 |

Linear CFR had the lowest largest and mean positive gains in all eight
matched games at this budget. Keep it as the default for this lesson.
The one-size game still uses 120 updates of 4,096 deals. Six-player
gains can miss stronger alternatives. They give no equilibrium bound.
Changing the menu, training schedule or later betting can change which
method performs best.

The [Rust example](../examples/raise_sizes.rs) writes signed changes in
bb per deal from first seat to big blind. For **largest** and **mean**,
replace each negative change with zero before summarizing all six seats.
**missing** and **under100** count decision and hand-class pairs with
zero or fewer than 100 supporting deals respectively. **bb** and
**first_caller** prefixes refer to the two decisions above. **fit_missing**
counts rows without a fitted action. Both the support counts and
strategies can vary with floating-point arithmetic across builds.

## Which method for a squeeze?

**Start with Linear CFR for this six-seat checkdown.** On this Mac it
left the smallest measured maximum gain to the fitted replies in each
of eight matched comparisons. They found larger gains on the bigger
tree with fewer training deals. You can [play the hand](squeeze.md) or use
**Compare CFR** on the table to check the default seed (42) for yourself.

[GTO Wizard's preflop description](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)
and [GTOpen](https://github.com/MatthewPDingle/GTOpen) discuss the
interaction between betting menus and later play. WSolver checks down
every called pot in this study. Different later bets, rake, stack depths
or rules for entering the pot change the game. A comparison with prices
from those products would need to control those differences first.

With a 1 bb big blind and an opening total of *x*, the next full raise
must reach *2x − 1* bb. The stack caps the total, including a short
all-in. See [Poker TDA rule 45](https://www.pokertda.com/view-poker-tda-rules/).
The menu builder checks each reraise against the biggest open. Earlier
bets and blinds count toward the call. A reraise can make both the opener
and a caller act again. Their training averages include their own previous
reach. Every folded player still takes two cards out of the deck.

| Totals in bb | Public nodes | Decisions | Training | Fit | Test |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2.5 then 10 | 1,272 | 607 | 120 × 4,096 | 524,288 | 131,072 |
| 2.5 or 5 then 9 or 12 | 4,832 | 2,299 | 16 × 10,240 | 131,072 | 32,768 |

Allowing voluntary limps as well would take the larger tree to
43,450 nodes. The separate [limp study](overlimps.md) allows multiple
calls of the big blind and a single round of raises. Both studies
share training code. The second round of raises adds no side pots
at equal stacks. The engine reuses chip payouts by public outcome
and winning subset, with folded contributions included.

### What the numbers measure

For each trained strategy, fit one alternative per seat. Test one
player changing at a time with fresh cards, scoring the original and
alternative on the same deals. For each seed, take the largest positive
mean gain across seats, using zero if all lose. Entries below average
those maxima over seeds 19450 through 19453 in big blinds per deal.
A smaller gain means these particular responses found less to exploit.

| Method | One of each | Two of each |
| --- | ---: | ---: |
| Linear CFR | 0.06631 | 0.23593 |
| Classic CFR | 0.13848 | 0.31381 |
| CFR+ | 0.19796 | 0.37835 |
| Linear CFR+ | 0.27051 | 0.44558 |
| DCFR | 0.17018 | 0.30639 |
| DCFR+ | 0.17966 | 0.35448 |

The menu and budgets change together between columns. Compare methods
within a column. With only four seeds, avoid ranking small differences.
The [raw rows](squeeze.csv) give signed seat gains with their paired test
standard errors. **bb_min**, **co_min** and **btn_min** count the fewest
supporting training deals among 169 classes at the squeeze, the opener's
reply and the caller's reply after a fold. **missing_fit** counts
unfitted class rows over the tree. The `*_ms` fields vary with load.

```sh
cargo run --locked --release --example squeeze -- study 8 4 > measured.csv
```

For a separate timing check on an M3 Max, five runs of each default-seed
game took the following median milliseconds to prepare and train. The
measurement excludes response fitting, testing and pricing. Every
decision record matched at one, four and eight workers.

| Totals | One worker | Four workers | Eight workers |
| --- | ---: | ---: | ---: |
| One of each | 897.60 | 272.88 | 179.26 |
| Two of each | 2,170.21 | 726.03 | 410.22 |

### When the same cards are useful

Compare actions on shared cards. To repeat the comparison, keep the
same trained strategies and use a fresh set of cards. The practice
check uses the regular **Compare EV** sample and then the same
proposal count starting at index 90,000,000 or later. The estimates
keep the blocker and reach corrections. A repeat comparison can
detect a price that changes sign. It cannot detect every mistake in
training. [Correlated chance sampling](https://arxiv.org/abs/2607.27035)
research motivates testing other sampling schedules. Correlating
successive deals would require rechecking the error calculation.

In a multiplayer game a small measured gain against selected responses
does not certify a Nash equilibrium. [Multiplayer regret minimization](https://arxiv.org/abs/1305.0034)
requires care about the strategy profile being evaluated. The recent
[work on safer multiplayer resolving](https://arxiv.org/abs/2611.25981)
also requires conditions beyond this test. **Train here** freezes the
earlier play. Use **Test both** to check how it changed the result.

## Which method after the call?

**Start with Linear CFR in this flop lesson.** It had the smallest
measured incentive to change in all 12 matched comparisons below.
The [walkthrough](after-call.md) shows a particular hand where its most
frequent action still earned less on two new samples. You can apply one
of the other five rules from **Compare six** and see how the same hand,
range and replies change.

### A repeatable comparison

Use the same preflop strategy for each pot and the same flop, Q♠ 8♥ 3♣.
Use one half-pot bet, rounded to the nearest half blind. Each seat
can check or bet before the first bet and call or fold after it. Later streets
run out with no more betting. The columns give the **mean of the largest
measured gains**, in big blinds, over four seeds. Smaller means the
particular changes tried here earned less.

| Local update | 23 bb squeeze, 2 live | 8 bb call, 3 live | 6 bb limped, 6 live |
|---|---:|---:|---:|
| Linear CFR | 0.02440 | 0.01808 | 0.17557 |
| Classic CFR | 0.09513 | 0.07829 | 0.19389 |
| CFR+ | 0.14808 | 0.16592 | 0.29623 |
| Linear CFR+ | 0.23918 | 0.23094 | 0.33829 |
| DCFR | 0.12819 | 0.12336 | 0.27931 |
| DCFR+ | 0.14883 | 0.15993 | 0.28355 |

From the source directory, run the command below. It uses eight workers,
preflop seed 42 and flop seeds 28190 through 28193. See the [72 rows](after-call.csv)
or the [Rust example](../examples/after_call.rs). The seed in the desktop
lesson is 42 for both phases, using separate intervals.

```sh
cargo run --locked --release --example after_call -- study 8 4
```

For each row, fit a change for each seat. Test it against the original
opponents on fresh deals. Evaluate both strategies on each of those deals.
The seat columns hold signed gains. Take the largest of those six numbers
and zero, then average those maxima by game and method. A folded seat
earns zero extra. **Compare six** shows the largest signed gain among
active seats for its single run. It can be negative.

- **What was held constant?** The same public tree, preflop weights, deal
  proposals and number of updates within each game. Each batch has 32,768
  attempts. The two smaller games use 80 batches and the six-player game
  uses 32. The clocks in the CSV measure training and fitted-reply work
  separately. Timing varies with machine load.
- **What changed?** Only the regret and average-strategy weights, including
  clipping where appropriate. The sampled trainer updates all seats after
  each batch. See [the local rules](../src/table/late/train/rule.rs),
  [discounted CFR](https://arxiv.org/abs/1809.04040) and
  [the DCFR+ comparison](https://arxiv.org/abs/2404.13891).
  This experiment did not measure the predictive methods in Study.
- **How much evidence?** The fit and test have disjoint proposal intervals.
  A missing action in the fit keeps the original policy. A seat's
  `_kept` column counts deals where that could matter. The six-player
  original policies used a fallback on 7 to 705 test deals per run.
  A seat's `_se` estimates uncertainty for a fixed pair of strategies.
  Picking a maximum favors noisy positive measurements. A fitted change
  can also miss better moves. This statistic gives no equilibrium bound.
  Four matched seeds on one board say little about other boards or trees.

### Why keep all six ranges?

A player who folded still held two cards. Each seat's prior weight for
a specific pair is the product of that seat's probabilities of taking
its recorded actions. The flop sampler rejects overlapping hands and
completes the board from the remaining deck. This preserves the effect
of earlier folds and calls. [HoldemResources](https://www.holdemresources.net/blog/card-bunching-effects/)
illustrates how folded hands alter later ranges. The Rust
[postflop-solver implementation](https://github.com/b-inary/postflop-solver/blob/main/src/bunching.rs)
precomputes weights for compatible folded hands. Here WSolver instead
samples the whole six-player deal, including players who folded.

For training, each live seat draws from a mixture of its normalized
preflop range and 25% uniform legal hands. This gives rare pairs more
chances to appear. Multiply by the product of target weights divided by
actual proposal weights, including rounding to 24-bit tickets. Pricing
draws directly from the preflop weights with the same correction. Practice
accepts a focused proposal with probability equal to that correction,
omitting the constant factor of any forced hand. Practice deals occupy
their own part of the stream.

### What recent sampling work changes

The [Poker AI overview](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
introduces the CFR family. How to draw deals and how to update regret are
separate engineering choices. [Generalized sampling](https://poker.cs.ualberta.ca/publications/AAAI12-generalmccfr.pdf)
explains the role of sampling probabilities. [Variance reduction](https://arxiv.org/abs/1809.03057)
uses baselines. [Correlated chance sampling](https://arxiv.org/abs/2607.27035)
changes how repeated chance visits share randomness. The estimates above
use separate proposals for the two test sets and pair actions on common
deals within each set. Adopting dependence across test deals would require
rechecking the error calculation.

The earlier profile assumes a checkdown. The flop strategy cannot change
the earlier incentives. [Safe multiplayer subgame resolving](https://arxiv.org/abs/2611.25981)
gives conditions for bounding the effect of an update against a blueprint.
This exercise has no such certificate.

The [Mac timing comparison](speed.md#practice-a-sampled-decision)
repeats these 72 training and response cases and five pricing
scenarios after the engine changes. The six update rules are unchanged.

## Which method on the turn and river?

**Keep a choice of methods.** Linear CFR had the smallest average
measured gain on all three flops above. On the [six later decisions](streets.md)
the leaders changed. For example, with two players left after a squeeze,
try **DCFR+** on the 4♠ turn or **CFR+** on the 7♣ river. In the
six-player pot try **Linear CFR** first. Change one setting at a time
in **Turn settings** or **River settings**. Recheck the individual hand.

The numbers are big blinds per deal. For each method and seed, take
the highest of zero and the six signed gains from changing just one
seat's play. Average these maxima across four seeds. **Lower is better**
against the specific responses tried. The bold number is the smallest
average in its row. Compare across a row since the pot sizes differ.

| Pot and street | Linear CFR | Classic CFR | CFR+ | Linear CFR+ | DCFR | DCFR+ |
|---|---:|---:|---:|---:|---:|---:|
| Squeeze, turn 46 bb | 0.19600 | 0.28674 | 0.12531 | 0.30990 | 0.12054 | **0.10961** |
| Squeeze, river 92 bb | 1.56599 | 1.51798 | **0.78514** | 1.53562 | 1.23911 | 1.12832 |
| Call, turn 8 bb | **0.01302** | 0.09748 | 0.12923 | 0.19169 | 0.08661 | 0.12830 |
| Call, river 20 bb | 0.16611 | 0.18649 | **0.15291** | 0.31296 | 0.17314 | 0.15964 |
| Limps, turn 6 bb | **0.14529** | 0.20918 | 0.27939 | 0.30469 | 0.23750 | 0.26720 |
| Limps, river 6 bb | **0.07608** | 0.17303 | 0.19483 | 0.23269 | 0.15168 | 0.18468 |

Count each game and seed separately and Linear CFR led 13 of 24 times,
CFR+ led 7, DCFR+ led 3 and DCFR led 1. Four seeds are too few to settle
close races, especially with a maximum that favors noisy positive estimates.

### Replay the comparisons

Start from Q♠ 8♥ 3♣ in the same three preflop games. Keep all earlier
actions and probabilities fixed, including the hands of players who
folded as possible blockers. Earlier postflop strategies use Linear CFR
with seed 42. Even the river run for CFR+ follows a **Linear CFR turn**.
Every new bet is half the pot. There are no raises or rake in this study.

- **Squeeze.** Big blind checks, button bets 11.5 bb, big blind calls.
  On 4♠ repeat with a 23 bb bet. Deal 7♣.
- **Call.** Big blind, cutoff and button check. On A♦ the big blind
  bets 4 bb and both others call. Deal 7♠.
- **Limps.** Everyone checks twice, first on the flop and again on 9♥.
  Deal T♥.

Run the [Rust example](../examples/after_call/streets.rs) with eight
workers and seeds 30310 through 30313. Compare [all 144 rows](streets.csv).
As above, each rule gets the same deal proposals for a given problem
and seed, and the response is fitted separately from its evaluation.
The two timings in milliseconds vary with hardware and load.

```sh
cargo run --locked --release --example after_call -- later 8 4
```

Look at `kq_count` before interpreting `kq_bet`. On the six-player river
only 59 to 66 training deals supported K♣ Q♦ for the first player.
The bet frequency varied from 0.05% to 68.19% across rules and seeds.
On 537 to 868 test deals per run an earlier or original move needed
a fallback. A range-wide gain, one hand's estimated price and the
payout on one deal answer three different questions.

[Compare two ways to sample a decision](line-sampling.md) with the
trained policy fixed, including a river example where more effective
deals gave a noisier estimate.

### What the next card changes

A turn estimate assumes no future river bet. On the river, a new choice
can change the final pot. As [depth-limited solving](https://arxiv.org/abs/1805.08195)
explains, a continuation in a game with private hands can depend on both
players' strategies. Summing the two gaps would mix different assumptions
about play. The [Rust postflop interpreter](https://github.com/b-inary/postflop-solver/blob/main/src/game/interpreter.rs)
also tracks public actions, cards and range weights. Here the draw still
has to account for six distinct private hands. No safety certificate
from [multiplayer resolving](https://arxiv.org/abs/2611.25981) is available
for these independent fits. There is no bound on the value of changing
the entire strategy.

## Training, search and reading an opponent

[Sampling](https://proceedings.neurips.cc/paper_files/paper/2009/file/00411460f7c92d2124a67ea0f4cb5f85-Paper.pdf)
reduces the work per pass at the cost of noisy estimates. [Deep CFR](https://proceedings.mlr.press/v97/brown19b/brown19b.pdf)
trains networks from sampled traversals and stores examples. Neither guarantees that a
large Omaha game fits in memory or that later weighting produces smooth results.

[Libratus](https://pubmed.ncbi.nlm.nih.gov/29249696/) refined a precomputed strategy during
play and repaired weaknesses in that strategy. [Pluribus](https://noambrown.com/papers/19-Science-Superhuman.pdf)
combined a blueprint with limited search and beat professionals in six-player no-limit play.
That match measured playing strength against those opponents.

[DeepStack](https://arxiv.org/html/1701.01724) used continual re-solving at each decision,
carrying its own range and opponent continuation values and using learned values at the
search limit. A fresh study with edited ranges lacks those [safety conditions](https://arxiv.org/abs/1705.02955).
Learning that a particular player underbluffs takes evidence across hands. A lock lets you
test that assumption. [Robust counter-strategies](https://proceedings.neurips.cc/paper_files/paper/2007/file/6e7b33fdea3adc80ebd648fffb665bb8-Paper.pdf)
weigh the potential gain against the cost of a wrong model.

## How to compare fairly on this Mac

The [Compact comparison](compact-experiment.md#repeat-the-comparison) shows how to run all nine methods.
The [alpha experiment](mac-experiment.md) timed separate Chop builds on one spot per street.
It predates Compact. Both variable schedules passed earlier on the flop. Stock had the
lowest river median. Compact checks after round one, every tenth round and at the limit.

1. Fix the release binary, hardware, worker count, precision, suit sharing and memory cap.
   Match the board, ranges, locks, payouts, full betting tree and any search cutoff.
2. Fix the planned horizon, time limit and gap target. Record seat order, averaging rule
   and check interval. To isolate a local update, hold the other choices constant.
3. Time from setup to the first **average** strategy report that meets the gap target.
   Include both best responses. Record the actual gap, rounds and peak memory.
   Keep timeouts and missed targets visible. Compare residual gaps at equal time too.
4. Warm up and interleave fresh runs. Report medians and spread for each spot.
