# Should you squeeze with king–queen?

Six players have 100 big blinds (bb) each. The first two fold. The cutoff
opens to 2.5 bb. The button calls. The small blind folds. You are the big
blind, holding a king and queen of different suits (**KQo**).

A **3-bet** is the next raise after someone opens. Count the big blind as
the first bet. A 3-bet after a raise and at least one call is a
[squeeze](https://upswingpoker.com/squeeze-play-poker/).

## Play before seeing the answer

1. Press **Command-K**, type `squeeze` and press Return. You can also choose
   **Tools → Table → 3-bet pots**.
2. On a first visit, choose **Practice squeeze**. On a trained table with
   the original sizes, choose **Squeeze → KQo → Practice here**. Switch
   to **Show table** if the hand grid is open.
3. Press **1** to fold, **2** to call or **3** to raise to 10 bb. You can
   also click a move. The app conceals its estimates until you choose.
4. Choose **Next hand** to try up to five different hands in the same spot.
   **See results** separates clear leads, hands to revisit and close
   decisions. Open a row to see both measurements again. **Study this hand**
   returns to the same table with that hand selected. **Back to pot** keeps
   the hand you had before practice.

A new round reuses the same two price checks. It draws hands from the
supported part of the range according to how often they reach this spot.
No starting class repeats within a round. The example cards illustrate
a class. Your answer history lasts for this round only.

## How much do you add?

The pot is **6.5 bb**. The big blind already paid 1 bb. The small blind's
0.5 bb stays in the pot after folding.

| Your move | You add | What happens next |
| --- | ---: | --- |
| Fold | 0 bb | Two players see the flop with 6.5 bb. |
| Call | 1.5 bb | Three players see the flop with 8 bb. |
| Raise to 10 bb | 9 bb | The cutoff faces a 7.5 bb call into 15.5 bb. |

Back at the table, choose **3-bet to 10 bb**. The cutoff gets another turn.
Fold as the cutoff. The button still needs **7.5 bb**. Calling brings the
pot to **23 bb**, including the cutoff's 2.5 bb. Try **Face 3-bet** and
call as the cutoff instead. The button now faces the same price with
23 bb already in the pot.

## Compare any two moves

Choose **Squeeze → KQo → Compare EV → Explain EV**. EV is the estimated
average result if you force one move and follow the trained strategies
afterward. A net value includes chips already committed. Folding costs
nothing more, yet its net value here is **−1 bb**. **Next pair** changes
which two moves you compare. **Swap moves** reverses the subtraction.

With the default sizes, Linear CFR and seed 42, the first sample gave
these estimates in big blinds. Each row tries every move on the same cards.

| Big blind | Call | 3-bet | 3-bet minus call | Gap standard error |
| --- | ---: | ---: | ---: | ---: |
| KQo | +0.124 | +0.250 | +0.126 | 0.380 |
| AA | +3.570 | +12.469 | +8.898 | 0.492 |
| Whole range | −0.502 | −2.186 | −1.684 | 0.033 |

Values are rounded independently. **Whole range** asks what would happen
if every reaching hand took the same action. It includes hands much weaker
than KQo. Choosing **AA** shows a larger difference, but only 69 supporting
training deals. You can inspect this estimate even though it falls below
the practice threshold.

### Why can a call and a raise both be too close to grade?

KQo had 108 supporting training deals. The first price check used about
633 effective deals for this hand. A second set of cards gave the 3-bet
an estimated edge of **0.387 bb** with a **0.404 bb** standard error.
Neither sample separates the call and raise clearly. Folding trailed the
raise by **1.250 bb** and **1.565 bb** on the same two checks.

For a clear lead, the chosen move has to beat every alternative by more
than two paired standard errors on both samples. A hand goes into
**Revisit** if the same alternative beats the chosen move by that margin
twice. Other answers stay ungraded. This is a learning aid. Both samples
use the same strategy, so they cannot tell how much another training run
would change the result. Selecting a comparison after looking at the data
also affects how you should interpret it.

Practice requires all suit combinations to have training support, at least
100 supporting training deals, positive reach and at least 100 effective
deals in each price check. It excludes missing strategies and unavailable
paired errors. In the default squeeze 78 of the 169 classes qualify.
If your selected hand has too little support, the app tells you and
shows another one. If none qualify, try **Practice first to act**.

## Try another amount

From the table, choose **Raise sizes → Two of each → Train with sizes**.
This gives every seat opening totals of 2.5 or 5 bb and 3-bet totals of
9 or 12 bb. Shortcuts use the first amount in each row. Use **First to act**
to play a different path. **Undo move** takes back one player's decision.

The smaller 3-bet must work after either open. A raise from 1 to 5 bb
adds 4 bb, so the next full raise must reach 9 bb. The app also permits
a short all-in, such as 100 bb over 99.5 bb. **Go back** keeps your
previous study. Training replaces it, keeping the selected hand and
the moves up to the first raise you removed.

Return to **Squeeze → KQo**. Training raised to 12 bb about **94.3%**
of the time. **Compare EV → Explain EV** shows the 12 bb raise earned
**0.032 bb less** than the 9 bb raise in this sample, with a **0.200 bb**
standard error. A move's frequency and its measured advantage answer
different questions.

## Can I play the flop?

Yes. Choose **Play a flop** for a [separate flop exercise](after-call.md).
To carry your own line forward, finish preflop with a call and choose
**Study this flop**. You need at least two players with equal stacks and
chips left. The earlier preflop strategy stays fixed.

## What this game leaves out

Everyone starts with a full deck range. The first player in must raise.
After the 3-bet, remaining players can call or fold. There are no 4-bets,
rake or postflop wagers. Showdowns include a five-card board. A folded
player's cards still block other hands. To study calls before an open,
use [Limp pots](overlimps.md). That lesson has a separate betting menu.

The six-seat trainer samples deals. It has no equilibrium certificate.
[Compare all six rules](cfr-research.md#which-method-for-a-squeeze)
or run the same example from the source directory.

```sh
cargo run --locked --release --example squeeze
cargo run --locked --release --example squeeze -- hand 8 99.5 100
```

The second command uses eight workers and one amount per betting round.
