# From three folds to your decision

You're in the big blind with A♦ K♠. The button opens to 2.5 big blinds
(bb). The small blind folds. How much do you have to add?

1. Choose **Tools → Table → Button & blinds**. You can also press
   **Command K** and search for `button & blinds`.
2. Choose **Big blind → Train all three seats**. The 4 bb pot includes
   your blind and the folded small blind. Calling costs another **1.5 bb**.
3. Keep **AKo**. The letter **o** means different suits. There are 12
   ways to hold this hand. **AKs** groups the four same-suit hands.
   The cards show one example. Click a square or use the arrow keys.

## What the numbers mean

The model reaches this decision on about 21.6% of all deals. Its big blind
folds 55% of the time across the whole range. With AKo it almost always
raises. Net values include chips already posted and the play that follows.

| Move | Additional cost | Estimated net | One standard error |
| --- | ---: | ---: | ---: |
| Fold | 0 bb | −1.000 bb | 0.000 bb |
| Call | 1.5 bb | +1.767 bb | 0.151 bb |
| Raise to 9 bb | 8 bb | +4.260 bb | 0.367 bb |

We price each choice using the same hidden cards. Raising earned an
estimated **2.492 bb** more than calling. Its paired standard error is
**0.253 bb**. Subtracting rounded values in the table can differ by
0.001 bb. The error describes sampling with the strategy held fixed.
It leaves out game simplifications and the effect of training again.

**Effective deals** accounts for the different chances that players
would take the earlier actions. For AKo about 1,066 equally weighted
deals would carry similar information. Hover over the count for the
training observations. Very rare branches need care. A missing frequency
bar means the chart can't show a trained mix.

If a later choice has no training data against the other players,
we try every legal move there to bound how much the estimate could
shift on this sample. We even let those choices depend on the hidden
cards, which can make the bound wide. Earlier action weights stay fixed.
This check and the sampling error answer different questions.

## Why does one hand qualify and another miss?

Choose **Compare runs** on the big blind chart after the button opens
and the small blind folds. The second strategy learns on different deals.
**First strategy** and **Second strategy** change the colors on the grid.
**Drill pool** marks the 29 hands that pass both checks.

With **AKo**, choose **Compare moves**. Each column starts with the net
from raising to 9 bb minus the net from calling 1.5 bb. A positive number
favors raising. We subtract the possible cost of missing later play and
three paired standard errors. The two runs use the same rule.

| Hand | Run | Raise minus call (bb) | Missing play | Three errors | Adjusted lead (bb) |
| --- | ---: | ---: | ---: | ---: | ---: |
| AKo | 1 | +2.492 | 0.020 | 0.759 | +1.712 |
| AKo | 2 | +2.879 | <0.001 | 0.888 | +1.991 |
| KQo | 1 | +0.516 | 0.004 | 0.749 | −0.237 |
| KQo | 2 | −0.036 | 0.007 | 0.808 | −0.851 |

The calculation uses the unrounded numbers. Press **Right** and **Down**
from AKo to see KQo. The second strategy raises about **99.6%** of the
time. On its fresh pricing deals, calling led by **0.036 bb**. Neither
run clears the margin. **Study only** leaves you free to inspect a close
decision without grading it.

**Swap moves** reverses the net difference. We still subtract the
allowance for missing play and the sampling error. You can compare
any two moves. The [eligibility checks](#practice-six-hands) consider
every alternative.

## Follow the next player

Select the **Raise to 9 bb** row. It's the button's turn again.
The button already put in 2.5 bb, so calling costs **6.5 bb**.
The new grid shows the button's possible hands. The selected square
stays on AKo as a point of comparison. The physical cards do not pass
from player to player.

**Step back** returns to the big blind. **All 14 spots** jumps directly
to any preflop decision. The numbers in a line show total bets in bb.
**BTN** means button, **SB** small blind and **BB** big blind.
**End** awards the pot to the last player. A **Flop** row takes you
to the cards. Choose **Back to chart** to return.

## Follow ace-king to the flop

From **Big blind**, choose **Call 1.5 bb**. You keep A♦ K♠ and see
A♥ 7♦ 2♣ in a 5.5 bb pot. Your hand makes top pair. The **85.9% showdown
share** counts your wins and your part of ties if the remaining players
see both cards without folding.

| Your choice | Model frequency | Estimated net |
| --- | ---: | ---: |
| Check | 13.6% | +4.060 bb |
| Bet 2.75 bb | 86.4% | +4.062 bb |

Even though the model usually bets here, the prices differ by only
**0.0022 bb**. The frequencies come from groups of hands and flops.
The prices use the cards you see. This model almost always raises AKo
before the flop. Following the call explores what would happen on a line
your hand takes less than 0.1% of the time.

1. Press **2** to bet. Now the button acts. Choose **Fold** to see
   your +3 bb net. The uncalled bet comes back to you.
2. Choose **Step back**, then **Call 2.75 bb**. Your net becomes +4.129 bb.
   The model calls more often with some hands than others. The price
   takes that change in your opponent's likely cards into account.
3. Choose **Replay this flop**, then **Check**. Have the button bet
   and compare folding (−2.500 bb) with calling (+4.190 bb). Those
   numbers still belong to you, including chips already in the pot.

Press **1** or **2** for the move on that row. **Esc** steps back.
At the first flop decision, **Esc** or **Back to chart** returns to
the preflop decision. At showdown, the estimate averages over the
remaining cards. It doesn't deal a single winning or losing board.

## Try your own cards

Choose **All 14 spots → 08 Big blind → Call 1.5 bb**. All three players
see the flop. The small blind acts first with 7.5 bb in the pot.

1. Choose **Change cards → Small blind**. Enter `6c 5c 2c 3d 7c`.
   Give your two cards first, then the three flop cards. You can also
   select a slot and click a card in the deck. The same card can't
   appear in two places.
2. Choose **Start flop**. You now hold 6♣ 5♣ on 2♣ 3♦ 7♣, with a flush
   draw and four ways to hit a straight on the turn. Your showdown share is 48.8%.
3. Compare **Check** (+0.075 bb) with **Bet 3.75 bb** (+2.323 bb).
   The model uses a 50/50 mix here. That mix alone gives no reason to
   treat the two moves as equally valuable with these exact suits.

**Start flop** keeps the preflop line and restarts the flop actions.
Only players who reached the flop can be selected. **Cancel** keeps
the current hand and moves. Changing the cards doesn't edit the chart
or retrain the strategy.

## What the flop price counts

Fix the player, the two cards and the flop. For every possible hand of
one other late seat, count the compatible hands of the remaining seat
and the possible turn and river pairs. That gives
1,081 × 990 × 903 = **966,381,570** combinations before weighting.
A folded blind can still block cards. The first three compulsory folds
have equal multiplicity for every remaining deal, so their common
factor cancels.

Weight the two hidden hands together by the opponents’ earlier play.
When you compare your own actions, keep those same hands and weights.
When you follow an opponent's action, update the weights. On every
remaining board the chips follow the [same settlement rules](../src/table/streets.rs)
as in training. Counting the cards exhaustively removes runout
sampling error here. The strategy still depends on sampled training,
similar flops still share actions and the model still has limited bet
sizes. A warning about untrained play shows how much later missing
decisions could affect a price with the earlier weights held fixed.

## Practice six hands

Choose **Try 6 hands**. Use a number key or click a move. The two training
runs start from scratch on separate deals. After answering, compare your
move with their shared preference. Choose **Review chart** to inspect the
whole range, then **Resume drill**. Finish the round to review any hand,
**Retry misses** or choose **New 6 hands**.

Each new mixed round visits every active seat twice. We vary hands, actions
and lines on purpose. A score of 5 out of 6 means five matches on selected
questions. It doesn't predict your win rate. The round stays in memory
until you quit.

To qualify in both runs, a hand must make up at least 0.1% of the
range here, appear on at least 64 reached training deals and have at
least 100 effective pricing deals. Earlier moves and the current actor
need training support. The same choice must appear at least 80% of
the time in both strategies. Against every alternative, we deduct
the worst sampled shift from untrained later play on both sides
and three paired standard errors of the original difference.
The remaining edge must exceed 0.05 bb. This is a filter for clear
examples. It gives no statistical guarantee after selecting the hands.

In this build 390 of 2,366 hand and decision pairs passed. In four more
runs on separate training and pricing deals, all 1,560 comparisons
kept the same top move by estimated net. The extra runs check the
ranking only. The app performs two training runs for practice.

## Practice one decision

1. Choose **All 14 spots → Practice map**. For the original big blind
   decision choose **06**. From **Compare runs** you can also choose
   **Try this spot**.
2. Pick a move. **Compare answer** shows what each run estimated for
   your move and the preferred one. When you match, it compares the
   preferred move with the next highest net in the first run.
3. Explore another square, **Reset to answer**, then **Back to hand**.
   Leaving the round keeps its place. Each spot has its own score and
   retries, separate from **Try 6 hands**. Return through the map or
   **Compare runs → Resume spot**.

The map counts starting hands out of 169 at each decision, with suits
grouped. It shows progress instead of counts once you start. These are
the initial counts in screen order.

| Spot | Actor | Hands | Spot | Actor | Hands |
| --- | --- | ---: | --- | --- | ---: |
| 01 | Button | 104 | 08 | Big blind | 0 |
| 02 | Small blind | 64 | 09 | Button | 0 |
| 03 | Big blind | 33 | 10 | Small blind | 0 |
| 04 | Small blind | 30 | 11 | Small blind | 0 |
| 05 | Small blind | 60 | 12 | Big blind | 47 |
| 06 | Big blind | 29 | 13 | Button | 11 |
| 07 | Button | 12 | 14 | Button | 0 |

**Study only** opens the chart. No hand at that decision passed all
the checks. Two other spots have only one qualifying move. The results
explain this after you finish. A six out of six there tells you very
little about what to do across the full range.

A new set uses fresh starting hands first. A spot with 11 qualifying
hands has only five new choices after the first six, so one repeats.
Retrying misses keeps the original set for this check.

### Export the two runs

From the repository root, run the [Rust example](../examples/late_reasons.rs).

```sh
cargo run --release --locked --example late_reasons -- 4 > decisions.csv
```

For **06**, filter on `node=5` and `hand=AKo`. The CSV uses internal
tree indices. Each row prices one action. `check` explains one run.
`exercise` gives the shared move if the hand qualified in both.
For KQo in the first run, `check=mix` ends the test before the margin
step, so `margin_bb` is blank. **Compare moves** still shows the
adjusted difference for your chosen pair.

Count each distinct node and hand once. The 10,816 action rows cover
2,366 pairs of hands and decisions. The [sampling study](late-cfr.md#does-more-even-coverage-help)
explains why the trainer still uses ordinary random deals.

## Check the strategy

Choose **Check strategy** from any chart. We let one player change
their strategy while the other two keep theirs. We fit that response on
2,097,152 deals and compare both strategies on 262,144 new deals.
Each row starts at the beginning of the game and averages over all hands.

| Player | Original net in bb | Response net in bb | Change in bb | One standard error |
| --- | ---: | ---: | ---: | ---: |
| Button | +0.2180 | +0.2420 | +0.0240 | 0.0040 |
| Small blind | −0.0955 | −0.0740 | +0.0215 | 0.0044 |
| Big blind | −0.1225 | −0.0802 | +0.0423 | 0.0043 |

The original column sums to zero. Each response plays a different game
against two unchanged opponents, so adding that column has no useful
meaning. A response can score worse if it fits the first sample too
closely. Even a small change leaves other possible improvements open.
The example alongside the table shows one move in that response.

## What this game leaves out

Six players start with 100 bb each, no ante and no rake. We deal all
twelve private cards. The first three players always fold. Their cards
stay out of the deck. Only the button and blinds choose moves.
An open is 2.5 bb, with one raise to 9 bb allowed. There are no limps.
The flop allows a check or half-pot bet, then a call or fold.
Turn and river check through.

Hands with the same starting class and similar flop strength and draws
share a strategy. This can hide differences in kickers, blockers and
board texture. This three-player training method has no general
equilibrium guarantee. See the [CFR research guide](cfr-research.md).

## Reproduce the preset in Rust

See [why the app uses linear CFR](late-cfr.md) and
[what changed in the Mac trainer](speed.md#button-and-blinds-training).

[Training](../src/table/late/train.rs) uses simultaneous, chance-sampled
linear CFR. All actions on a deal use the same strategy during a batch.
[The public tree](../src/table/streets/button.rs) uses four ticks per bb.
Divide chip estimates and errors by four. Use `wsolver::table::late`
with seed 42, four workers, 1,024 batches of 1,024 deals and the
remaining default settings. Proposal ranges below exclude their end.

| Call | Proposal range |
| --- | --- |
| `train` starting at zero | 0..1048576 |
| `Profile::evaluate` with `evaluate::RECOMMENDED` | 1048576..3145728 for fitting, 3145728..3407872 for scoring |
| `Profile::prices` with `skip = 2359296`, `proposals = 524288` | 3407872..3932160 |
| `train` again starting at the end of pricing | 3932160..4980736 |
| `Profile::prices` with zero skip and 524,288 proposals | 4980736..5505024 |

Pass the second prices to the first chart set's
[`practice` method](../src/table/late/practice.rs) or
[`drill` method](../src/table/late/practice/round.rs). The starter
shuffle key is 184. For the four extra comparisons, repeat the last two
rows starting each training run at the previous end. For each selected
hand, compare its first-run choice with every other action using
the new [prices](../src/table/late/chart.rs).

## Price one flop in Rust

Keep the profile returned by [training](../src/table/late/train.rs).
Follow the button open, small blind fold and big blind call in
`profile.tree()`. The first flop node after that call has index 12.
Keep `seat` at 5 for the big blind even when the button is acting.
For the three-player 6♣ 5♣ example, use node 15 and seat 4.

1. Parse `Ad Ks` and `Ah 7d 2c` into card IDs, using
   `chop_solver::cards::parse_card` for each card.
2. Build [`Runouts::new(hand, flop, 4, &cancel)`](../src/table/late/runouts.rs)
   once for the cards. Reuse the table as the players act.
3. Use [`profile.flop_line(node, seat, &cards)`](../src/table/late/flop.rs)
   to weight the remaining hands. Pass the public node index.
4. Call [`line.price(4, &cancel)`](../src/table/late/flop/price.rs).
   Read `equity` as a share from 0 to 1. Divide `net.ticks` and each
   available `moves[i].after` value in ticks by four. A missing price
   means the model never takes that opponent action.

Construction and pricing both return `Ok(None)` if cancelled. A change
of hand or board needs fresh runouts. Changing a bet only changes the
public node and hand weights.
