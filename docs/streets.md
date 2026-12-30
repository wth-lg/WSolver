# Play one hand through the river

You have K♣ Q♦ on Q♠ 8♥ 3♣. You raised before the flop and the button
called. You have top pair with a king kicker. Would you bet into the
button or check first?

## Try a hand

On a fresh launch, choose **Play to river** on Home. You can also press
**Command-K**, type `play river` and press Return.
**1** chooses the left action, **2** the right. To follow the first deal,
check and call whenever the button bets.

| Board | Pot before you act | Your moves |
| --- | ---: | --- |
| Q♠ 8♥ 3♣ | 23 bb | **1** to check, **2** to call 11.5 bb |
| Turn 4♠ | 46 bb | **Deal turn**, **1** to check, **2** to call 23 bb |
| River 7♣ | 92 bb | **Deal river**, **1** to check |

You can press Return to deal the next card. **Check down** skips further
betting. If you fold, the opponent's hand stays hidden. After a completed
deal press **R** to keep the same starting pair, or **N** to draw another.
The [quick flop exercise](after-call.md) has a separate shortcut, `play flop`.
Switch back with `play river` to resume the full hand during this session.

## Where did the 92 bb go?

Choose **Why this result?** to see the best five cards. The button checked behind with A♥ 8♣.
Your pair of queens beat a pair of eights. You receive 92 bb, including
the 44.5 bb you put in, for a **47.5 bb profit**. A big blind (bb)
is the unit for every payment.

Choose **Back to deal**. Open **Action history** with **H**. Select
**Before flop** to start at the blinds. Use the left and right arrows to see what changed.
A player’s total includes earlier payments, including posted blinds.

| Seat | Before flop | Flop | Turn | Total paid |
| --- | ---: | ---: | ---: | ---: |
| Cutoff | 2.5 | 0 | 0 | 2.5 |
| Button | 10 | 11.5 | 23 | 44.5 |
| Small blind | 0.5 | 0 | 0 | 0.5 |
| Big blind, you | 10 | 11.5 | 23 | 44.5 |
| **Pot after this street** | **23** | **46** | **92** | **92** |

The big blind already had 1 bb in the pot, so raising to 10 added 9.
The button had paid 2.5 and called for 7.5 more. The cutoff and small
blind folded. Their 3 bb stayed in the pot. The first two seats folded
without paying. Close history to continue exactly where you left off.

## Would you make the same choice again?

From the deal, choose **Review my moves**. Pick a street or use the arrows.
The gap is the estimated net value of your move minus the alternative,
in bb. These are prices against many possible opposing hands.

| Decision | Your move | Alternative | Sample 1 | Sample 2 |
| --- | --- | --- | ---: | ---: |
| First on flop | Check | Bet 11.5 | +0.122 | +0.180 |
| Facing flop bet | Call | Fold | +25.316 | +25.358 |
| First on turn | Check | Bet 23 | −0.334 | −0.456 |
| Facing turn bet | Call | Fold | +36.466 | +36.754 |
| First on river | Check | Bet 46 | −4.057 | −4.108 |

On the turn, betting earned more than checking in both samples. Once
you checked and faced a bet, calling earned more than folding.
You can improve the first choice even when you played the second well.

Each street assumes later streets check through when pricing the
current move. Earlier prices stay fixed if you play another street.
**Never add these gaps.** The samples share a strategy and use separate
deals to evaluate it. Standard error describes sampling noise. More
training or a different bet menu could change the strategy itself.

**Try deal 3 with the same pair.** Check and call each bet. The turn
is 7♣ and the river is 4♣. You lose 90.5 bb to A♣ 8♣, a flush.
Calling the final bet still led folding by +51.027 and +48.847 bb in
the two samples. You knew the board and your cards when you called.
You only learned about the flush at showdown.

## Follow a different line

1. Choose **Study flop** on the flop review. **Follow actions** lets you
   make decisions for either player. Press **1** to check. Press **2**
   to make the button bet. The pot now holds 34.5 bb.
2. Choose **Inspect range**. The big blind is acting again. Select
   **KQo → Choose suits** and choose K♣ Q♦. The two call prices include
   the 10 bb already paid. Folding shows a loss of 10 bb.
3. Choose **Back to line**. Call, then **Choose turn**. Pick 4♠ and
   **Solve turn** to reproduce the 46 bb pot. Choose **Back to cards** and
   try K♣ instead. Your example king is now on the board, so the preview
   picks a new example hand. Select 4♠ again.
4. Choose **Turn settings**, enter 35.5 bb and try **DCFR+**. Choose
   **Apply settings → Solve turn → Follow actions**. Press **2** to bet
   and **2** to call. The pot now holds 117 bb, with 43 bb left each.
   **Choose river** opens the deck. Pick 7♣, then **River settings →
   25% pot**. The preview shows **Bet 29.5 bb** after rounding. Apply,
   solve and follow the actions. A bet and call make a 176 bb pot with
   13.5 bb left for each player.
5. **Back to cards** returns to your selected card. **Back to line**
   restores the actions. Use **Undo move** or **Start over** to change
   earlier choices. Return to the opening hand and **Back to review**
   to see your original prices.

The first player can have any hand that took the public line. The
example pair selects a price after training. Every actual deal must
fit all six hands and the board without a repeated card. Even folded
players remove cards. A range count for one seat is a count before
checking the other five hands.

[Compare six training methods](cfr-research.md#which-method-on-the-turn-and-river)
on these two streets with the earlier moves held fixed.

[Try a cutoff decision after four calls](line-sampling.md) and see
why a large sample may still have very little evidence for one hand.

## What this exercise solves

The public history starts from a six-seat cash study with equal
100 bb stacks and no rake. Two to six players can see the flop.
The button is the dealer. Postflop play starts with the first remaining
seat to the dealer's left. **Play to river** starts you in that seat.
You can also [practice a single decision](call-drill.md) as any player
with a choice left, then play out the same deal.

Each betting round permits checks and one opening bet. Facing that bet
a player can call or fold. Practice uses half the pot on later streets,
rounded to the nearest half blind and capped at the remaining stack.
There are no raises after the flop in this exercise. A matched all-in
ends betting. A new card starts a separate calculation that keeps
earlier play fixed. No full-hand equilibrium is certified.

To replay the two deals from the source directory with eight workers,
run these commands. The printed flop is sorted. The three cards have
the same suits and ranks as in the app.

```sh
cargo run --locked --release --example after_call -- journey 8 1
cargo run --locked --release --example after_call -- journey 8 3
```
