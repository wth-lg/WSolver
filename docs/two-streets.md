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

## Try this on your Mac

Choose **Study turn** on Home, or press **Command-K** and search for
`turn and river`. The first calculation trains both games on your Mac.
You can cancel while it runs. Returning to the shortcut in the same app
window keeps your place.

**Where did the pot come from?** Choose **Action history** or press **H**.
The small blind and big blind post 1.5 bb between them. Step forward to
the 23 bb flop and the 11.5 bb bet and call. The final 46 bb includes
21.5 bb each from the two remaining players, 2.5 bb from the cutoff
and 0.5 bb from the small blind. Press **H** again to return.

### Does the rest of my range play this way?

Choose **Read guide** or press **I**. With river bets available, K♣ Q♦
bets about 66 times in a hundred. Its betting frequency fell by
34.07 percentage points. Your whole range went from 91.88% to 67.59%.
The change before rounding was −24.29 percentage points.

**Compare hands** ranks the 1,128 individual pairs by their influence on that change.
Multiply a hand’s share of the range by its change in betting frequency.
The largest movements in either direction come first after weighting.

| Group | Hands | Share of range | Contribution in percentage points |
| --- | ---: | ---: | ---: |
| Bet more | 58 | 8.95% | +3.78 |
| Bet less | 462 | 47.98% | −28.07 |
| Similar | 608 | 43.06% | −0.01 |

Similar means the two percentages are less than one point apart. The
display rounds each number separately. Pick **Bet more → Hand 1**. A♦ A♣
goes from 67.85% to 99.97%. Under **Bet less**, 7♠ 7♣ is first.
Even though the board is the same, individual hands can move in opposite
directions. Use **Choose hand** on the main comparison to return to K♣ Q♦.

### How can calling lose money and still be better?

Return to the main comparison and choose **Follow bets** or press **F**.
Check with **1**, then bet 23 bb as the button with **2**. Each seat has
its own example cards. They describe separate hands drawn from the two
ranges. The first player has no access to the second player’s cards.

With K♣ Q♦, choose **Read prices** or press **E**. Look at **Played mix**,
which follows the trained choices later in the hand.

| Move | Whole hand | From now |
| --- | ---: | ---: |
| Fold | −21.5000 bb | 0.0000 bb |
| Call 23 bb | −3.1994 bb | +18.3006 bb |

You already paid 21.5 bb. Folding gives up that amount. Calling recovers
18.3006 bb on average compared with folding. Both columns give the same
difference. **Best later play** lets you improve your own later decisions
against the opponent’s fixed strategy. The call then shows +18.3325 bb
from now.

### What if both players check?

Use **Back to results → Follow bets** to begin at the turn again.
Press **1** twice. Choose **River report**.

- **Range** compares 48 cards across all possible private hands.
  Select J♦. It appears 2.035% of the time on this line and the
  average net result with that river is +14.9448 bb.
- **This hand** keeps K♣ Q♦. That leaves 46 possible rivers. The J♦
  chance changes to 2.264%. Its net result is +29.4904 bb. Your cards,
  the betting and the four hidden folded hands affect the weights.
- **Rank cards** lets you sort and filter. With **Range** selected,
  combine **Pairs the board** and **Spades**. The remaining cards have
  a 4.27% combined chance. The big blind bets 37.92% on those rivers.
- Choose **See river** on the card grid or open a row in the rankings.
  Compare the two prices and follow either action. **Undo** goes back
  one step, including the river card itself.

### Try five hands

At the beginning of **Follow bets**, choose **Practice here** or press
**P**. Press **1** to check or **2** to bet. When facing a bet the same
keys fold or call. The frequencies and prices appear after your answer.
Press **E** for both prices and **N** for the next hand.

For a repeatable example on the starting turn, try
`1 N 2 N 1 N 2 N 1 S`. **Set results** shows **1.1651 bb** of estimated
cost per decision. The first hand, A♠ Q♥, cost 3.2129 bb by checking.
Choose its row for the exact prices, then return to the same set.
**Repeat this set** restores those hands with a blank score.
**New hands** draws another set.

The app draws up to five distinct private hands, weighted by their
chance of reaching this decision. It removes each hand before drawing
another. Your score averages your answered choices, including those
with zero estimated cost. It describes a small practice sample.
A move that costs very little may be part of a useful mixed strategy.
This set stays in the current exercise. [Saved drills](saved-drills.md)
covers the separate street-by-street exercises.

### Change the calculation

- **Back to cards** keeps the earlier line. Choose another turn,
  change the turn size under **Turn settings**, then choose
  **Include river**. To get here from your own two-player flop line,
  follow the betting to the end of the flop and choose **Choose turn**.
- **River options** lets you change the bet, the training method or the
  number of rounds. Try PDCFR+, 75% pot and 25 rounds. The turn bet
  frequency with K♣ Q♦ becomes 71.62% on 4♠. The game gap rises to
  0.379576 bb. Several inputs changed at once. Use the [controlled
  comparison](#how-the-nine-methods-did) to isolate the method.
- With the starting settings the big blind can gain 0.012362 bb
  by changing strategy against a fixed opponent. The button can gain
  0.011689 bb. Their average is the **0.012026 bb** gap. This describes
  the entire conditional game given the earlier strategies, allowed
  sizes and board. A particular hand can have a larger error.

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
