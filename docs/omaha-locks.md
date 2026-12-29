# When should queens call a pot-sized bet?

Press **Command-K**, type `omaha locks` and press **Return**. If you’re
typing in an editor, click **Find** instead. Keep the draw at **25%**
and choose **Solve the call**.

The opponent bets 100 into 100 on K♣ T♦ 7♥ 4♠ 2♣. You checked with
Q♥ Q♦ J♥ 3♠. Under the Omaha rule you use exactly two hole cards and
three board cards. Your pair beats the missed draw and loses to three kings.

Before the bet, the opponent is equally likely to have either hand.

| Opponent’s hand | Times dealt | Times betting |
| --- | ---: | ---: |
| K♥ K♠ 9♥ 8♦ | 100 | 100 |
| Q♣ J♠ 9♠ 8♣ | 100 | 25 |

Only **25 of 125 bets** are bluffs. If you call five times, you expect
to win 200 chips once and lose 100 four times. That averages **−40 chips
per call**. Folding costs zero from this decision. The mark on the bar
shows the one win in three you need to break even.

## Move the bluff rate

Below **Bluff with the missed draw**, choose **50%**, then **75%**.
Each choice sets kings to bet every time and solves again. Only at 50%
does the bet contain exactly one bluff for every two bets with kings.

| How often the draw bets | Bluffs among bets | Call minus fold, chips | Best choice | Cost to the bettor per starting hand |
| ---: | ---: | ---: | --- | ---: |
| 0% | 0% | −100 | Fold | 25 |
| 25% | 20% | −40 | Fold | 12.5 |
| 50% | 33.33% | 0 | Either | 0 |
| 75% | 42.86% | +28.57 | Call | 12.5 |
| 100% | 50% | +50 | Call | 25 |

The last column starts **before the bet**. With both players free,
queens earn 25 chips on average. When the draw bets only 25%, queens
can fold every time and still win the pot when the draw checks. That
earns 37.5 chips per starting hand. The bettor gives up 12.5.

Choose **Back to totals** to compare those results. **Back to hand**
returns to the example. **Close example** returns to your previous
Omaha screen, including any draft.

## Try a different assumption

Start at 25% again. On the left, open **Hands** with **H**. Select the
kings, choose **Set percentages**, change **Bet 100** to 50 and choose
**Solve mix → Follow move**. With 25 bluffs and 50 bets with kings,
the call breaks even. Any mix of calls and folds has equal value here.

In your own [Explore streets](local-tools.md#explore-omaha-streets)
game, stop at a decision with more than one action. Select a hand and
choose **Lock hand** or press **L**.

1. Choose an action to play every time, or **Set percentages** for a mix.
   With two actions the other percentage fills in. With more actions,
   enter all percentages to a total of 100. You can use two decimal places.
2. Open **Hands** to change another four-card hand at the same decision.
   Each hand keeps its own mix. Both players can adjust everywhere else.
3. Choose the action to inspect in **After…**, then **Follow move**.
   Other hands may still bet when your selected hand always checks.
   The reply accounts for the whole betting range and card removal.
   A line that never occurs has no conditional reply to inspect.
4. **Unlock** removes the current hand’s restriction. Remove the last
   one to see the original totals. Leave the lock screen to discard
   the experiment. Your saved setup and practice strategy stay intact.

A lock fixes the exact hand, public board and action history. It lasts
for this comparison. It sets no target for the total frequency across
hands and makes no assumption about the same opponent in other spots.

## How reliable is the difference?

**Original** lets both players adjust. **Locked** keeps each specified mix
even when another action would pay more. The reported gains measure how
much each player could improve alone within the rules of that solve.
At a locked hand the player still gets to optimize later decisions.

In heads-up chip play, each player can secure at least the pot minus the
opponent’s best reply. Their own best reply supplies an upper estimate.
WSolver compares the two resulting ranges and rounds the cost outwards.
A restriction on just one seat cannot improve that seat’s game value.
If the range includes zero, the estimated change may come from stopping
early. **Provisional** indicates a solve that missed its goal.

In the [prize example](local-tools.md#call-for-chips-or-prizes), players
outside the hand can gain or lose prize value too. Use the separate
prize changes and gains. The two-player chip bound does not apply.

## Reproduce the method choice

From the source root, run

```sh
cargo run --release --locked --example omaha_locks
cargo run --release --locked --example omaha_locks -- --methods
```

The [first run](../examples/omaha_locks.rs) uses Stock on the five locks.
The second trains the original game and all five restrictions with each
of nine rules. The two legal deals have 500 chips behind each player,
one pot-sized bet and no raises. We allowed two threads, alternating
updates and 4,096 rounds. The goal was a mean unilateral gain of at most
0.0001% of the starting pot, measured every 32 rounds.

| Method | Goals met out of 6 | Original rounds | Total rounds |
| --- | ---: | ---: | ---: |
| Stock | 5 | 4,096 | 4,384 |
| HS-15 | 5 | 4,096 | 4,256 |
| HS-30 | 5 | 4,096 | 4,256 |
| CFR+ | 5 | 4,096 | 5,920 |
| DCFR+ | 5 | 4,096 | 4,256 |
| DCFR | 5 | 4,096 | 4,448 |
| PCFR+ | 6 | 192 | 544 |
| PDCFR+ | 6 | 64 | 224 |
| Half | 6 | 160 | 512 |

Every miss was on the original game. **PDCFR+** reached all six goals
in the fewest total rounds, so this lesson uses it. Stock remains the
general default. [Timings on ten games](omaha-methods.md) show why
elapsed time can favor a different method on a larger tree.

The `released_gap_pct` column keeps the trained strategy and allows each
player to deviate without the locks. For the 25% case it is about 18.75%
of the pot, despite the tiny locked gap. The bettor could exploit a
defender who always folds by betting all the missed draws. By contrast,
`cost_low_chips` and `cost_high_chips` compare two games after both sides
have had a chance to adapt. Their range contains 12.5 chips.
