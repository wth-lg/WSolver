# Five calls. Do you check or raise?

Open **Tools → Table → Limp pots → Train six seats**. You can also press
**Command-K**, type `limp pots` and press Return. Everything runs on this Mac.

If the training run rarely saw your hand, try [extra training](retraining.md).
Compare responses and test both plans before changing your play.
For two different raises at the same decision, try [Raise sizes](raise-sizes.md).

## Follow the chips

A **limp** is a call of the big blind before anyone raises. **bb** means
big blinds. The six players start with 100 bb each. With five calls,
including the small blind adding half a blind, the pot is **6 bb**.
You already posted 1 bb in the big blind.

- **Check** adds nothing. All six players see the flop.
- **Undo move → Raise to 2.5 bb** adds 1.5 bb. The first caller gets
  another turn. The pot is 7.5 bb.
- **Call 1.5 bb** makes the pot 9 bb. **Fold** at the next seat. The
  folded player's first 1 bb stays in the pot. Their cards still block
  everyone else's cards.
- **Face a raise** takes you back to the first caller. Call five times
  to see the six-player pot of 15 bb. **First to act** starts over with
  just the 1.5 bb in blinds.

The default allows one raise to 2.5 bb. There is no second raise, rake,
ante or betting after preflop. When at least two players remain, the
solver deals the board and awards the pot at showdown. These limits can
change a hand's value substantially. If you want to bet on the flop,
try [Button & blinds](button-and-blinds.md).

## Read a hand

Choose **Five limps → All 169 hands**. Click a square or use the arrow
keys. Pairs run down the diagonal. **s** means the same suit and **o**
means different suits. KQo stands for king-queen offsuit. The cards on
the right illustrate a hand. They never lock a player's private cards.
Every seat starts with all 1,326 physical combinations.

Each colored strip shows how often the trained player takes each
action. A missing strip means no training support. The support count
includes training deals where every opponent gave positive probability
to their earlier moves. A tiny probability counts once, just like a
large one. Gold below 100 is a reminder to look closer. It has no
statistical guarantee. The second count shows how many distinct suit
combinations contributed.

With the initial Linear CFR strategy, KQo checks **89.9%** after five
limps. Only **35** training deals supported that hand. All 12 offsuit
combinations appeared. How well does the strategy play it?

### Compare EV

Choose **Compare EV**. Expected value is average net profit in bb from
the start of the hand. The solver tries every move on the same fresh
deals. Everyone follows the trained strategy afterwards.

| KQo after five calls | Net bb | Difference from check | Standard error of difference |
| --- | ---: | ---: | ---: |
| Check | +0.136 | Base | — |
| Raise to 2.5 | +0.643 | +0.507 | 0.133 |

The raise did better against these strategies despite the high check
frequency. That is a reason to question the sparse training. The test
uses about 522 effective deals for this hand. **Gap SE** describes
sampling noise for the difference with strategies fixed. Training can
vary much more. Don't grade a decision from these percentages alone.

Choose **Whole range**. Forcing *every* big-blind hand to raise instead
of checking gains an estimated 0.080 bb here. That answers a different
question from finding the strongest action for each hand.

Select **76s → Face a raise**. The first caller already put in 1 bb.
Folding loses exactly that blind. Calling returns about −0.241 bb
net. The **vs Call** column shows fold minus call, −0.759 bb, with a
large 0.404 bb standard error. The earlier blind matters in the net
column and cancels from the difference.

### Why the deal count changes

The app skips the deals used for training and testing alternative play.
Starting at proposal 1,146,880, it tries 65,536 deals before any action,
98,304 after one, 163,840 after two and 262,144 later. A repeated
calculation with the same settings replays the same proposals.

- **Uniform** draws directly from a full deck at the start or after
  folds alone. The earlier folds still affect each deal's weight.
- **Focused** draws likely hands for each seat given earlier moves.
- **Mixed draws** give a player acting again more chances to see hands
  they rarely played the first time. The command calls this Balanced.

Both weighted methods reject conflicts and correct for how often they
propose each hand. **Accepted** counts legal deals for the chart.
**Effective** accounts for the weights of the selected deals.
A missing estimate means no sampled deal contributed weight. **Estimated
line frequency** includes the entire sequence from the first seat.

The same 262,144 attempts after a raise over five calls produced prices
for 101 classes with focused draws and 169 with mixed draws. The latter
gave 76s about 132 effective deals but reduced the whole-range effective
count from 65,752 to about 41,513. A broader sample makes some
hand-level comparisons easier at the expense of aggregate precision.

## Compare CFR methods

Choose **Compare CFR** to run six update rules. All use the same
491,520 training deals, 120 batches, eight workers and seed 42. For
each method, fit an alternative strategy for each seat on the next
524,288 deals. If there are no fit observations for a decision and hand,
keep the original play. Test each seat's changes alone on the same
131,072 new deals. The other five seats keep their strategies.

Read **Gain** as the change in that seat's bb per deal. **SE** is the
standard error of the paired change on the test deals. The summary
counts losses as zero. The seat view retains each signed value.
Smaller gains mean the fitted change helped less. This experiment can
miss better choices. It cannot certify a multiplayer equilibrium.

Select a method to preview its results. **Back to pot** or Escape keeps
your current strategy. **Use DCFR+ in this pot**, for example, opens
that strategy at the same decision and hand. Reopen **Compare EV** to
price the new strategy. To restore the first method, select **Compare
CFR → Linear CFR → Use Linear CFR in this pot**. The comparison stays
in memory while you use other tools. Closing the app ends the lesson.

### Do the same choices hold up on other seeds?

The [200 raw results](overlimps.csv) include three separate panels
run on an Apple M3 Max with eight workers. All cases train on the
same number of deals. Each uses the same fit and test sizes as the app.

| Rule in app | CSV rule | Median training ms | Median mean gain | Median largest gain |
| --- | --- | ---: | ---: | ---: |
| Linear CFR | Linear | 217.9 | 0.01894 | 0.03642 |
| Classic CFR | Classic | 209.0 | 0.02955 | 0.04546 |
| CFR+ | Plus | 639.5 | 0.04638 | 0.06626 |
| Linear CFR+ | LinearPlus | 589.6 | 0.06598 | 0.09772 |
| DCFR | Discount | 486.6 | 0.03910 | 0.05826 |
| DCFR+ | DiscountPlus | 630.3 | 0.04345 | 0.06279 |

On seeds 4200–4211, Linear had smaller mean and largest gains than
each other method on **12 of 12** seeds. Classic trained a little
faster. We kept Linear for this specific game and budget. Changing the
game, the sampling or the number of updates can change the result.

The first eight seeds (42–49) favored fewer updates. Linear with 60
updates beat 120 on mean gain in six runs and on largest gain in seven.
On 24 new seeds (1249–1272), 120 beat 60 on mean gain in **20 of 24**
runs and on largest gain in **15 of 24**. The 60-update median training
time was 186.4 ms, compared with 221.8 ms for 120. The app spends more
time checking a strategy than training it.

### Replay the study

Run these commands from the Rust project. The first two are quick
examples. The last three repeat the full panels and can take several
minutes.

```sh
cargo run --release --locked --example overlimps -- line 8
cargo run --release --locked --example overlimps -- response 8
cargo run --release --locked --example overlimps -- pilot 8 > pilot.csv
cargo run --release --locked --example overlimps -- schedules 8 > schedules.csv
cargo run --release --locked --example overlimps -- rules 8 > rules.csv
```

The **line** command compares 65,536 focused proposals immediately
after training with the next 65,536 uniform proposals. It uses a
different interval and count from the app. **response** matches the
app's first-caller interval. Different samplers can produce different
cards at the same index.

Each panel warms up once and rotates method order. In the combined CSV,
`panel` gives the command, `train_us` and `eval_us` are elapsed
microseconds, and `fit` and `test` count deals. The columns `max`
and `mean` use nonnegative gains. `signed` is the mean before flooring.
For each position, `base`, `reply`, `gain` and `se` are the original
value, alternative value, paired change and standard error, all in bb
per deal. Timing varies with machine load.

See [the research notes](cfr-research.md#six-players-and-five-limps)
for the traversal, sampling corrections and limits of this experiment.
