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

## Follow the next player

Select the **Raise to 9 bb** row. It's the button's turn again.
The button already put in 2.5 bb, so calling costs **6.5 bb**.
The new grid shows the button's possible hands. The selected square
stays on AKo as a point of comparison. The physical cards do not pass
from player to player.

**Step back** returns to the big blind. **All 14 spots** jumps directly
to any preflop decision. The numbers in a line show total bets in bb.
**BTN** means button, **SB** small blind and **BB** big blind.
**End** awards the pot to the last player. **Flop** includes flop play
in the estimate and ends the preflop chart.

## Practice six hands

Choose **Try 6 hands**. Use a number key or click a move. The two training
runs start from scratch on separate deals. After answering, compare your
move with their shared preference. Choose **Review chart** to inspect the
whole range, then **Resume drill**. Finish the round to review any hand,
**Retry misses** or choose **New 6 hands**.

Each new round visits every active seat twice. We vary hands, actions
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
