# What if training barely saw your hand?

Choose **Tools → Table → Limp pots → Train six seats**. After five calls
the big blind can check for free. The example hand is **KQo**, a king
and a queen of different suits. The strategy checks 89.9% of the time.
Only 35 training deals supported this choice. How much can you infer?

Choose **Compare samples** in the hand explanation to separate changes
from [fresh deals and new strategies](raise-sizes.md#why-did-the-answer-change).

## Read one hand

1. Choose **Train here**. Keep KQo selected. The original game stays
   intact. Everyone can play differently from this decision on.
2. Choose **Explain hand**. Compare the estimated profit from raising
   to 2.5 big blinds (bb) with checking. The comparison uses the same
   cards for each action and for both sets of strategies.
3. Choose **Original grid** and **New grid**. The colored bars show how
   often the selected strategy takes each action. Use the arrow keys
   to move to another hand. Press Escape to return to the numbers.
4. Choose **Follow replies → Raise to 2.5 bb**. Look at the first caller
   with KQo. Their call rate rose from 27.1% to over 99.9%. That helps
   explain why raising can earn a different amount. You are inspecting
   a hand in each range. These two players can never hold the same card.
5. Try **Call 1.5 bb** and fold the next four hands. The first caller and
   big blind still contest 9 bb. Read the contributions at showdown.
   **Undo reply** steps back and **Restart** returns to the decision
   where extra training began. **See prices** restores your original hand.

| Big blind with KQo | Raise rate | Supporting deals | Raise minus check | Standard error |
| --- | ---: | ---: | ---: | ---: |
| Original | 10.059% | 35 | +0.5287 bb | 0.0645 bb |
| Trained here | 99.935% | 4,216 | +0.1763 bb | 0.0703 bb |

Both rows use **2,220 effective deals** for this price after weighting.
The original check earned about 0.114 bb net per deal. Raising earned
about 0.643 bb against the original responses and 0.291 bb against the
new ones. The comparison uses more and different deals than
[Compare EV](overlimps.md). Expect slightly different estimates.

The gold training count flags fewer than 100 deals where all other
players could reach that decision. Those deals can carry unequal weight.
An empty frequency means there was no support. The standard error (SE)
describes noise from the fresh cards, assuming fixed strategies. A gap
within two standard errors is hard to interpret. This rule of thumb can
give false alarms, especially when browsing many hands.

## Try a different plan

Choose **Test both**. The test covers all hands from the decision where
you chose **Train here**. WSolver tries an alternative plan for each player
in turn. For example, choose **Hijack**. The player gained about 0.416 bb
against the original opponents by switching. Against the new opponents,
the separately fitted alternative gained about 0.00009 bb.

Each gain compares switching to keeping the corresponding plan. Only
one player switches at once. A negative gain means the alternative did
worse. **Change** is the second gain minus the first, paired on the same
deals. Select a seat for its error estimate. Even with many observations,
the test can miss a better plan. A small gain cannot certify equilibrium.

### When extra training exposes a problem

1. Choose **Back to hands → Back to pot → Compare CFR**.
2. Select **DCFR+ → Use DCFR+ in this pot**. Choose **First to act**
   and **Call 1 bb** once. The hijack is next.
3. Choose **Train here → Test both → Under the gun**. This player has
   already called, but may face a raise later.

The first caller's measured gain from a switch goes from **0.03345 bb**
to **0.06521 bb**. The change is +0.03176 bb with a paired SE of
0.00210 bb. The larger gain flags a possible weakness. This is why
**Back to pot** always returns to the original game.

The example uses six equal 100 bb stacks, one raise to 2.5 bb, no
rake or ante, and no postflop betting. All earlier actions remain fixed,
including folds. Players who get no further decisions have no alternative
to test. The Mac keeps just the current comparison in memory. Changing
the starting decision or method replaces it.

## Reproduce the two examples

Run in the source directory. The first command prints the five-call
lesson. The second prints the one-call counterexample.

```sh
cargo run --release --locked --example retrain
cargo run --release --locked --example retrain -- caller 8
```

The two longer commands produce the raw tables in the
[0.73.0 release](https://github.com/wth-lg/WSolver/releases/tag/v0.73.0).
Append a space and `1` after the worker count to keep only seed 42.

```sh
cargo run --release --locked --example retrain -- study 8 > Sampling.csv
cargo run --release --locked --example retrain -- lines 8 > Decisions.csv
```

The [Rust example](../examples/retrain.rs) uses half-blind chips
internally and reports gains and SEs in bb. Each group of six rows
corresponds to one test. Blank results indicate seats with no decisions.
`rows` counts starting classes across the seat's later decisions.
`min_dealt` is the smallest unweighted number of deals for a class.
`no_support` and `under_100` count rows using positive opponent reach.
`fit_original` and `fit_new` count rows with observations for fitting.

## What changed across seeds?

**Sampling.csv** contains 204 tests, each with six seats. Keep seed 42
for the walkthrough. For each of the six methods and 16 fresh seeds
(16500–16515), compare two ways to draw hands during extra training.
For each profile take the largest positive tested gain across seats,
using zero if no gain was positive. The table gives medians in bb.

| Method | Original | Focused draws | Mixed draws in the app |
| --- | ---: | ---: | ---: |
| Linear CFR | 0.43569 | 0.00321 | 0.00483 |
| Classic CFR | 0.26683 | 0.01591 | 0.01663 |
| CFR+ | 0.20264 | 0.01323 | 0.01431 |
| Linear CFR+ | 0.19257 | 0.03307 | 0.03292 |
| DCFR | 0.23341 | 0.01187 | 0.01334 |
| DCFR+ | 0.21296 | 0.01406 | 0.01547 |

The original and new strategies each faced their own alternatives.
The largest measured gain decreased in 96 of 96 mixed trials. Focused
draws gave a smaller largest gain than mixed draws in 72 of 96 pairs.
Coverage explains our choice for the app. With mixed draws, every
class at every seat was dealt at least 135 times. Up to 33 of the
5,408 decision rows still lacked support. With focused draws, up to
2,510 lacked support. Different methods imply different starting
distributions. This table cannot select a universal winner.

**Decisions.csv** covers nine paths. For seed 42 it includes all six
methods. For eight other seeds (17300–17307) it uses Linear CFR and
DCFR. Across those 16 additional trials after one call, the largest
tested gain decreased every time. At the first caller's seat it
**increased** by more than two paired SEs in 12 trials. Check that
seat with `spot=first` and `seat=UTG`.

| Spot | Actions before extra training |
| --- | --- |
| first, two, bb | One, two or five calls |
| raise | Five calls and a raise |
| paid | Five calls, a raise and one call |
| early | Opening raise |
| late | Five calls, a raise, call, fold, fold, call |
| dead | Fold, raise, fold, call |
| tight | Four folds |

The [research notes](cfr-research.md#extra-training-at-one-decision)
describe the weighting, independent deal intervals and limits of this test.
