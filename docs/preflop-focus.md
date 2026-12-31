# Facing a 4-bet with K♣ Q♦

On Mac, open **Deep preflop** on Home. To answer five questions without
seeing the prices, choose **Practice first** and [start the
drill](#play-before-seeing-the-prices). To study K♣ Q♦ now, choose
**Solve here**.

You started with 100 big blinds. The first player raised to 2.5 bb, four
players folded and you raised to 10 bb in the big blind. The first player
raised again to 24 bb. There is 34.5 bb in the pot, including the small
blind's 0.5 bb. Calling costs **14 more**. If you call, the pot will
contain 48.5 bb. This study deals the board without further bets.

| Your move | Net from hand start | Net from here | Sampling error¹ | K♣ Q♦ | All reached hands |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fold | −10.0000 bb | 0.0000 bb | 0.0000 bb | 0.02% | 1.25% |
| Call 14 bb | −6.0425 bb | +3.9575 bb | 0.0903 bb | 99.96% | 71.90% |
| Raise to 55 bb | −12.2504 bb | −2.2504 bb | 0.1969 bb | 0.02% | 26.85% |

**Why call if the hand loses money?** You cannot recover the 10 bb by
folding. The call gives up about four fewer big blinds on average. These
prices include the cost of the move. Do not subtract another 14 bb.
A raise can face a fold or call. The menu stops at the fourth raise.

¹ One estimated standard error from 65,536 fresh deals with this hand.
All moves use the same hidden cards, board and stream of later decisions.
The error on a difference also uses the covariance of the two payoffs.
It does not cover the uncertainty of training or changing the game.
The range column leaves 0.0027% for classes without a measured strategy.
Displayed percentages round independently.

## Play before seeing the prices

1. From Home, choose **Deep preflop**. You can also use **Command-K** and
   type `deep preflop`. Returning to the tool keeps the last table open.
   For this exercise start on a fresh launch with the six-player default.
2. Choose **Practice first** or press **P**. The first question shows
   8♠ 5♠. The three numbered moves are Fold, Call 14 bb and Raise to 55 bb.
   Make a choice before reading the frequencies. The public table stays
   the same for all five hands.
3. Try this sequence to see a range of results. Press **N** after each
   move. You can click **Finish** after the last one.

| Cards | Key | Your move | Other move | Check 1 | Check 2 |
| --- | ---: | --- | --- | ---: | ---: |
| 85s | 1 | Fold | Call | −0.9592 | −1.0214 |
| KQo | 2 | Call | Fold | +3.9062 | +3.7871 |
| AA | 3 | Raise | Call | +18.5782 | +18.8927 |
| 44 | 2 | Call | Raise | +3.9100 | +3.6159 |
| A8s | 3 | Raise | Call | −5.1012 | −5.1297 |

These are **differences in big blinds**. A positive number means your move
earned more in that check. Each check uses 32,768 deals. Both moves see
identical cards within a check. Each new check uses a separate set of
cards. The players keep the same strategies throughout.

The summary shows **3 ahead and 2 behind**. Choose 85s or press **1**.
Folding gave up about 1 bb relative to calling on both checks. The solver
still folded this hand 8.92% of the time during the fit. A frequency
describes the trained strategy. The comparison asks how much a change
would earn against those players. Press **Escape** to return to the
summary. **Retry these five** keeps the same deals. Change the first and
last choices to calls to see five leads. **Deal five more** draws a
different set. Leaving practice clears the answers.

The **s** means the two ranks share a suit. **o** means different suits.
There are 134 starting classes with enough training for this round. They
account for 99.96% of the estimated range. More likely hands appear more
often and a class cannot repeat within one round.

**Ahead** means the choice beat every alternative by more than twice
the estimated error of the difference in both checks. **Behind** means
one alternative beat it that way both times. **Close** covers small or
conflicting differences. **Limited** withholds a verdict for previews or
weak evidence. For example, calling with AQs in a later round trailed
raising by 0.0767 bb on one sample and led by 0.2015 bb on the other.
No score here predicts the outcome of an actual hand.

## Follow the prices on Mac

**Back to prices** after practice or **Solve here** (**S**) at the
starting table opens the K♣ Q♦ answer above. The **Hand** column applies
to those cards. **Range** covers all hands that reach your seat. Try
these in order.

- **Compare prices** (**D**). Pick **Call 14 bb** as the reference. The
  raise is 6.2079 bb lower. The error on that difference is 0.1176 bb.
  Press **Escape** to go back.
- **Solve report** (**I**). The three fits used 393,216 training deals
  in total. On new deals, the proposed change to the whole range earned
  0.0393 bb more, with an estimated error of 0.0128 bb. This is a
  different question from the value of your call with K♣ Q♦.
- **Earlier moves** (**H**). Follow the arrows to the raise to 24 bb.
  Open **Inspect range** (**G**). The first player had already opened
  with KQo 88.06% of the time. Raising again 8.43% of the time leaves
  about 7.42% of the original KQo combinations by weight, before removing
  other seats’ cards. Press **Escape** three times to return.
- **All 169 hands** (**G**). Press **→** to move from KQo to QQ, then
  **Return**. Most hands start with a 1,024-deal preview. **Refine
  prices** (**R**) checks this hand on 65,536 new deals. The raise price
  from here moves from +19.3676 to +20.1176 bb and its error falls from
  1.6002 to 0.2004 bb. Training stays at 9,313 visits to QQ.
- **Back to moves**. Try **Raise to 55 bb** followed by **Fold**.
  The table shows 79.5 bb paid in, 31 bb returned to the big blind and
  48.5 bb won. **Back one move** (**←**) reverses the last public action.

## Change the game or save a setup

**Table setup** (**T**) changes the seat count from two through nine.
Under **Stacks & ante** enter big blinds in steps of 0.5. The ante comes
out of each starting stack. **Raise sizes** uses totals for the round,
including blinds and excluding antes. Apply the setup before solving.
A short player can call for less. The game handles uncalled chips and
side pots.

In **Solve options** (**O**) start with **Auto**. A reply after earlier
moves uses 256 batches. The opening budget depends on the table, menu
and memory setting. A 64-batch first move is a preview. A wider tree may
fill the budget. Try fewer sizes or more memory. **Earlier play** (**E**)
can keep Linear CFR fixed while you compare the six reply methods.
**First solve only** keeps the opening strategy for earlier moves.
**Sparse moves** revisits poorly observed actions. **Every move** trains
each earlier decision again before taking the next step.

**Setups → Saved setups** keeps up to 24 named decisions on this Mac.
Select a name to review the table, then **Use setup** to replace the
current decision. **Manage** lets you rename it or confirm removal.
For another Mac, choose **Copy setup** and paste the text into **Setups**
there. The file holds the game, public moves and resolved solver settings.
It omits private hands, answers and training progress. After loading, run
a fresh calculation. The [live progress slots](local-tools.md#save-live-progress)
belong to a different study tool.

## Reproduce the example in Rust

```sh
cargo run --locked --release --example preflop_focus -- hand 6 3 Kc Qd 8
```

Try `hand 9 4 Qs Qd 8`. This puts two queens in the opening seat facing
a 55 bb raise. The five arguments specify seats (2–9), raises so far
(0–4), the two private cards and workers (1–16). The [Rust
example](../examples/preflop_focus/hand.rs) uses seed 42. Blinds are
0.5 and 1 bb. Players can limp. Raise totals are 2.5, 10, 24 and 55 bb.
There is no rake, ante or postflop betting here. Those assumptions matter.
[GTO Wizard's multiway preflop setup](https://blog.gtowizard.com/introducing-multiway-preflop-solving/)
also covers options such as rake and straddles. Do not take these prices
as recommendations for a game with different rules.

## What happened to the earlier hands?

The opening fit used 64 batches of 1,024 deals. At the earlier raise to
10 bb, hands updated in fewer than eight batches accounted for 79.15% of
that move's weight. A single batch can contain many visits. WSolver trained
that earlier decision again before fixing the raise. After the new fit,
0.169% of the next raise's weight came from unobserved choices. The final
reply used 256 batches and the KQo class received 8,428 visits.

The [selective option](../src/table/external/profile/route.rs) starts a
new fit when more than a quarter of a move's weight comes from hands with
fewer than eight updates, or over 0.5% comes from missing observations.
These are practical warnings. They measure one seat's likelihoods before
other seats' cards are removed. Earlier fits can also be kept intact or
repeated at each decision. The new fits change the earlier strategy, so
a difference in the answer may reflect a different opponent range.

An unobserved row has **no recommendation**. When a calculation needs
that row to continue, it uses equal probabilities and records the
fallback. The earlier fits keep a likelihood per physical pair for each
seat, including folded seats. A suited class has four pairs, a pocket
pair six and an offsuit class twelve. The final range weights also
account for clashes with the other players' cards.

## What the solver samples

The [Poker AI overview](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
suggests sampling large games. With six seats, limps and three raises,
the example already has 83,092 public positions. Adding a fourth raise
exceeded the old 262,144-position budget. The [new traversal](../src/table/external/trace.rs)
can reuse up to 4,096 shallow public positions and compute the rest on
demand. The sparse strategy table stores only visited positions and
classes. If it fills up, training stops with a memory message.

* [External sampling](https://proceedings.neurips.cc/paper_files/paper/2009/hash/00411460f7c92d2124a67ea0f4cb5f85-Abstract.html)
  tries each move for the seat being trained. It samples the opponents'
  moves using their current probabilities. That already accounts for
  opponent reach. Each batch holds the strategies fixed and updates all
  seats together. Workers reduce observations in a fixed order.
* [OpenSpiel's discussion of averaging](https://github.com/google-deepmind/open_spiel/issues/47)
  explains why counting only sampled visits can distort a strategy.
  The [sparse table](../src/table/external/profile/book.rs) integrates
  each policy against the cumulative probability of that player's own
  earlier actions, including batches in which the row was idle.
* [Sequential importance sampling](https://www.stats.ox.ac.uk/~deligian/pdf/sc5/notes/notes8.pdf)
  lets the [dealer](../src/table/external/profile/direct.rs) draw only
  compatible pairs and correct for the changing available weight.
  Effective deals equal the squared sum of weights divided by the sum
  of squared weights. This measures concentration of the deal weights
  alone. It cannot establish how close play is to equilibrium.

## How the six updates compare

```sh
cargo build --locked --release --example preflop_focus
target/release/examples/preflop_focus quick
target/release/examples/preflop_focus compare > comparison.csv
target/release/examples/preflop_focus validate > validation.csv
target/release/examples/preflop_focus draw > dealing.csv
```

Each method receives the same earlier fit and random deal assignments
for a given line, seed and budget. The comparison keeps that opening
fixed so the methods face the same opponents' earlier ranges. It does
not refit sparse earlier moves like the hand example. In particular,
with nine seats after three raises, the largest fallback percentage
among earlier moves had a median of **67.51%** across the ten seeds.
These are difficult examples of the given distributions.

The [check](../src/table/external/profile/price/check.rs) uses 512 fresh
deals per class to choose a possible change, then 65,536 separate,
naturally weighted deals to compare that change against the existing
mix. Later strategies stay fixed. The hand example uses 1,024
deals per class. Its own 65,536 private hand deals follow both samples.

| Update | Median gain after 64 batches | Median paired standard error |
| --- | ---: | ---: |
| Linear CFR | +0.0930 bb | 0.0201 bb |
| DCFR | +0.2868 bb | 0.0234 bb |
| Classic CFR | +0.3084 bb | 0.02505 bb |
| DCFR+ | +0.3549 bb | 0.0236 bb |
| CFR+ style | +0.3787 bb | 0.0241 bb |
| Linear CFR+ | +0.5550 bb | 0.0291 bb |

A smaller gain means this **particular change** found less value.
Linear gave the smallest observed gain in all 60 comparisons across
two, six and nine seats, one or three raises and ten seeds. With six
new seeds, Linear was lowest in 24, 36, 36 and 27 of 36 comparisons at
16, 64, 256 and 1,024 batches respectively. The [summary](preflop-focus.csv)
contains all 30 combinations of method and experiment, including timing
and negative results. The raw commands report payoffs in ticks, two per bb.

A noisy chart can choose a worse move. At 1,024 batches, 33 of 36
Linear changes lost money on the new deals. A negative change is
possible even when a better action exists. This check cannot certify
an equilibrium or show that retraining the reply improves the original
game. See [multiplayer subgame resolving](https://arxiv.org/abs/2611.25981)
for the distinction. The [two-street comparison](two-streets.md) instead
measures full two-player best responses in a different game.

On this M3 Max with eight workers the median opening fits took 15,
246 and 459 ms for two, six and nine seats respectively. In 30 paired
comparisons per table size the sequential dealer delivered 1.41×,
2.58× and 6.88× as many effective deals per second as whole-deal
rejection at the median. Rejecting deals avoids some traversals, so it
can finish the same proposal count sooner while keeping far fewer hands.
Other builds were active. Timings vary with the menu and machine.
