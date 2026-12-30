# When a river bet changes the turn

You hold **K♣ Q♦** in the big blind on **Q♠ 8♥ 3♣ 4♠**. The button is
the only opponent left. There are **46 bb** in the pot and you both have
**78.5 bb** behind. Will a bet on the next card be possible?

| Choices the game allows | Check now | Bet 23 bb now | How often K♣ Q♦ bets | Whole range bets |
| --- | ---: | ---: | ---: | ---: |
| The river must check through | +18.8287 bb | +18.9470 bb | 99.88% | 91.88% |
| Either player can bet the river | +16.1127 bb | +16.1555 bb | 65.81% | 67.59% |

**Read across one row.** In the second game the two choices are only
0.0428 bb apart, about four hundredths of a big blind. A mixed strategy
can use both. A small change in prices can move the frequencies a lot.
These are estimates of average winnings across compatible hands and
cards, including the 21.5 bb already paid. The other player chooses
differently in the two games. Subtracting values down a column would
compare two different games.

If both players check and the **J♦** lands, the second game now has an
actual decision. Checking earns +28.7429 bb and betting 23 bb earns
+29.4904 bb in this calculation. The first game can only go to
showdown. The turn player did not see that jack in advance.

## Follow the hand

```sh
cargo run --locked --release --example two_streets -- hand 8 100 4s
```

The last three arguments select eight workers, 100 alternating rounds and
the four of spades. Try `Ad` or `8c`. On the ace of diamonds, K♣ Q♦ bets
3.69% with future betting and almost 100% when the river must check through. Use the same private
hand in both games for a fair comparison.

The cutoff opens, the button calls, the big blind squeezes to 10 bb and
only the button calls. On the flop the big blind checks, the button bets
11.5 bb and the big blind calls. The earlier [six-seat strategy](after-call.md)
holds fixed. The sampled flop uses Linear CFR, balanced proposals and
seed 42. The new two-player game allows one half-pot bet on each included
street, no raises and no rake. Both players can check when free. Both can
call or fold to a bet. Amounts round to the nearest half blind.

The first action price follows the measured strategy afterwards. The
second takes the best available later choices against the same opponent.
The **gap** is half the sum of the two players' gains from switching to
their best replies. It measures how much either side could improve on
average in this particular game. It gives no error bound for one hand,
for earlier choices, for other bet sizes or for a different opponent.
A 0.05% target here means 0.023 bb in the 46 bb pot.

## Why keep the four folded ranges?

Earlier bets and folds give information about the cards that have left
the deck. See the [HoldemResources illustration](https://www.holdemresources.net/blog/card-bunching-effects/).
With both live hands specified, there are 44 unseen cards. Once all four
folded pairs are known, just 36 positions are left to draw from. The
solver averages over the possible folded pairs with their earlier
action weights. With K♣ Q♦ against 9♦ 8♦ in this example the river
probability of 7♠ is 2.047946% and that of J♦ is 2.394120%. With
uniform folded ranges both would be 2.272727%. An opposing hand is
specified here to explain the arithmetic. The trained players cannot
see one another's hands.

[Two folded ranges](../src/table/deals/bunching.rs) form a table of
four-card unions. [Combining the two tables](../src/table/deals/bunching/four.rs)
computes the chance that subsets of up to five cards occur in the folded
hands. [Inclusion-exclusion](../src/table/deals/bunching/four/river.rs)
gives the probability that none occur there. For a specific river,
divide the availability of both live hands plus that river by 36 times
the availability of the live hands alone. The largest inclusion table
has 1,712,304 entries instead of storing all 377,348,994 eight-card sets.

The [river groups](../src/table/turn/runouts.rs) keep physical pairs in
strength order. Both live players have 1,128 hands before choosing a
river and 1,081 each after removing that card. Each player has different
weights. Their sets of legal pairs match, so one symmetric matrix can
serve both directions. Its 448,727,424 bytes are shared by the two games.
The solver checks that summing over the rivers recovers each starting
hand probability. Every action history has its own strategy, and
turn updates see only the sum across future cards.

## How the nine methods did

[All 1,215 checkpoints](two-streets.csv) cover 243 runs. Each method got
100 rounds with measurements every 20 rounds. The order rotates by card.
The table reports the final gap as a percentage of the starting pot over
nine turn cards with river betting. **Within target** counts final gaps
at or below 0.05% of the pot.

| Method | Median gap | Largest gap | Within target | Median training time |
| --- | ---: | ---: | ---: | ---: |
| DCFR+ | 0.03111% | 0.04097% | 9/9 | 4.06 s |
| Stock | 0.04226% | 0.06358% | 6/9 | 3.92 s |
| HS-15 | 0.04455% | 0.06126% | 5/9 | 4.43 s |
| HS-30 | 0.04965% | 0.07480% | 5/9 | 4.41 s |
| DCFR | 0.05455% | 0.08206% | 3/9 | 3.99 s |
| Half | 0.07168% | 0.09978% | 0/9 | 3.86 s |
| CFR+ | 0.08759% | 0.11831% | 0/9 | 4.00 s |
| PDCFR+ | 0.09037% | 0.12063% | 0/9 | 3.93 s |
| PCFR+ | 0.10226% | 0.13696% | 0/9 | 4.00 s |

Start with **DCFR+** on this line. It had the smallest gap on all nine
boards with river betting and on eight of nine with the river checked
through. PDCFR+ did better in a separate small custom game. These nine
turns all start at one flop and share the same earlier strategy. They
do not predict the best update rule in every game.

The [Poker AI overview](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
introduces sampling, approximation and search. Here the turn is small
enough to visit every available card before updating the shared policy.
We use the [same rules](../src/postflop/update.rs) as the other full-width
comparisons. See [discounting and predictors](https://arxiv.org/abs/2404.13891),
[time-varying schedules](https://arxiv.org/abs/2404.09097) and the
[research notes](cfr-research.md). The local predictive updates and
averaging conventions matter when comparing across implementations.

## Repeat all runs

```sh
for mode in compare checkdown cached
do
  cargo run --locked --release --example two_streets -- "$mode" 8 100 4s 2d Qh Ad Tc Kd 9h Js 8c > "$mode.csv"
done
```

* `compare` trains both streets together.
* `checkdown` still visits every card at every pass but forbids river bets.
* `cached` plays that same checkdown game. It combines win, tie and loss
  probabilities before training. A separate tie count preserves odd chips.

The direct and cached checkdowns agreed on all 405 gap measurements,
all 162 final seat returns and both betting rates in each of the 81
matched runs at CSV precision. In this run training was faster with
caching in 81 of 81 cases. The median paired ratio was **7.54×**.
The checkdown cache adds 61,074,432 bytes and needs one traversal
workspace. The numeric payloads were 559,361,664 bytes for river betting,
475,330,176 for direct checkdown and 510,415,488 for cached checkdown.
These sizes cover matrices, scratch space and strategy arrays. Allow
extra memory for earlier ranges, folded-card tables, the app, threads
and allocator overhead.

The measurements used eight workers on an Apple M3 Max. Other builds
and checks were running. The three modes were measured in separate
batches. `elapsed_ms` includes training and measurements up to the
listed round. It excludes initial fits, building the matrices and cache,
and compilation. `final_bb_net` and `final_btn_net` include earlier
payments. Their sum is 3 bb from the folded players. The last two
columns are the big blind's opening bet rates for the whole range and
for K♣ Q♦. A blocked pair has no frequency. The fallback count is the
number of positive-weight seat and hand combinations that used an
untrained earlier policy. A zero count cannot establish the accuracy
of those earlier policies.
