# Would you bet top pair after calling a 4-bet?

Start from Home on a fresh launch. Choose **Deep preflop**, then **Call
and choose flop** or press **F**. You called 14 big blinds (bb) with
K♣ Q♦ as your example hand. You each have 76 bb left. The small blind's
half blind is still in the middle, so the pot is 48.5 bb.

The board picker opens on **Q♠ 8♥ 3♣**. You have top pair. Try one of
these first.

* **Practice flop** hides the answers until you play. The first five
  questions use different hands at the same decision.
* **Solve flop** shows you how the big blind plays K♣ Q♦. Use this
  option to follow the example below.
* **Five new flops** keeps the preflop betting and changes the board
  for each question. Your private hand changes too.

To change the board, select the card you want to replace, then choose
its replacement. The deck starts in **Classic**. Hearts and diamonds
are red. Spades and clubs share dark ink. On Home, **Four colors**
makes diamonds blue and clubs green.

## What did I just solve?

The [preflop calculation](preflop-focus.md) assumes no betting after
preflop. The new game keeps the earlier moves and all six players'
ranges, including the hands of players who folded. Now you can bet
on the flop. After this round, the solver deals the remaining cards
without more bets. No rake is deducted.

Choosing a turn later lets you solve a new round at that point.
It does not update the flop prices. To see how the **possibility**
of a river bet changes a turn decision, try the separate
[Study turn example](two-streets.md).

If you chose **Solve here** first, you can reach the same board by
selecting **Choose flop** on the preflop prices. If you played the call
at the table, select **Continue to flop**. The shortcut appears at a
closing call or check when at least two players can still bet.

## Why is checking worth 9.67 bb?

At **Standard**, press **S** to solve. The first row shows a
**99.22%** check frequency for K♣ Q♦ and **90.83%** for the entire
range. A frequency says how often the trained strategy takes a move.
It is not the chance of winning the hand.

| Price when checking | What it counts |
| --- | --- |
| +33.6662 bb from here | Average return after accounting for future payments, starting now |
| +9.6662 bb net | The same return less the 24 bb you already put in |

You can have a good reason to call even if your whole-hand price is
negative. You cannot recover the chips already paid by folding.

Choose **Compare moves** or press **C**. On the first 4,096 draws,
checking leads betting 24.5 bb by **0.6340 bb**. Select **Check on new
deals** or press **R**. On 8,192 fresh draws, the difference is
**0.4543 bb** in the same direction. The paired standard errors are
0.0973 and 0.0712 bb. The same deals are used for both moves within
a comparison. This helps separate a difference between moves from
variation in the cards.

**Both sets use the same training.** At Quick preview, betting leads on
both samples instead. When the choice matters, increase the training
budget, check how the prices change and consider another betting menu.
The second sample alone cannot tell you whether training has finished.

## Find a different hand

Press **Esc** until you return to the flop prices. The following tools leave the
trained strategy alone.

* **Explain hand** or **E** highlights the five cards that play.
  With K♣ Q♦, two remaining queens make three of a kind on the turn.
* **Browse hands** or **G** opens the starting-hand grid. Choose
  **Filter hands** and **Top pair**. There are 120 combinations in this
  group, accounting for 21.50% of the range. The solver weights them by
  how often they reached this point.
* In **Filter hands**, open **Move report** and use **Next move**
  to inspect the bet.
  Top pair bets 15.63% of the time. Betting every top pair instead
  would earn an average of +10.6607 bb net at the current prices.
* Choose the **Set** filter to see nine combinations, worth 3.95% of
  the range. **Practice group** starts with 8♦ 8♣. Checking leads
  by only 0.1138 and 0.0600 bb on the two samples, so the hand gets no
  grade. Choosing another example in the grid changes which price you
  inspect. It does not force a player to hold that hand.

## Play to the river

Start at the original K♣ Q♦ flop prices. A number plays the move on
that row. Each row shows the action for the seat whose turn it is.
The example hand is a reference for that seat. The two opponents
never hold the same cards in one deal.

1. Press **1** to check. The first raiser is now acting. Press **2** to
   bet 24.5 bb and **2** again to call as the big blind. The pot is
   97.5 bb.
2. Select **Choose turn → 4♠ → Solve turn**. Check
   twice with **1**, **1**.
3. Select **Choose river → J♦ → Solve river**.
   The 49 bb bet has a net price of **+57.2678 bb**. Press **2** to
   see the response in a 146.5 bb pot.
4. Choose **Review line** or press **H**. Visit the preflop tab to
   check the earlier raise to 24 bb and call of 14 bb. Select a later
   street to see the money added by each move. **Back to prices**
   returns to the same decision.

Use **Undo move** to return to the decision before the 49 bb bet.
Editing a later card does not let the earlier players see that card.

## Practice without hints

From the original flop prices, choose **Practice here** or press **P**.
Try the following answers. Press **N** after each one.

```text
1 N 2 N 1 N 2 N 1 N
```

Two choices are ahead and three are behind. Select hand 5. With Q♦ 3♦,
checking gave up **1.3120 bb** on one sample and **1.3252 bb** on
the other. The first choice counts. Return to the results and choose
**Retry these hands**. Try four checks and then a bet. All five answers
are now ahead on the same deals. **Five new hands** draws another set.
Close or weakly supported comparisons stay ungraded.

For a different board each time, choose **Five new flops** or press
**J** in the board picker. You can also start from the flop in
**Review line**. Each new board follows the preflop ranges. The solver
replays the earlier flop actions that lead to the selected decision,
then asks you to play. You can answer the first question while the Mac
prepares the others.

## Compare all legal deals

To remove pricing noise, start from the preflop table. Choose
**Table setup → 2 seats → First move → Apply setup**. Select **Face an
open**, then **Call 1.5 bb → Continue to flop**. Use the default board.

At Standard, checking K♣ Q♦ returns **+2.8727 bb** net, **0.1178 bb**
more than betting. **Strategy check** or **I** reports the maximum
gain available to each player against the other strategy. Their average
is **0.011711%** of the 5 bb pot. This figure covers this flop betting
game. It says nothing about the quality of the opening ranges.

With only two seats dealt, the app can price every legal hand pair and
board finish. To try a short exercise, set **Board options → Quick
preview → Apply options** before solving and choose **Five new flops**.
The same five numbered answers as above give four ahead and one behind.
A difference within 0.01 bb gets no grade, even with complete pricing.

With extra seats, **Strategy check** tries a different strategy for one
player at a time and checks it on fresh deals. A change can look good
on the search sample and lose on the next. The check is an estimate
even if only two players remain. See [how Auto chooses a method](board-methods.md).

## Make it your own

* Before solving, choose **Board options** or **O**. **Bet sizes**
  changes the legal moves. **Mac limits** shows the planned memory
  and lets you limit the workers. **CFR method** explains the update
  rule. A manual choice stays in effect for later cards until you
  select **Use automatic**.
* To save a board decision, open **Review line → Board setup**,
  enter a name and choose **Save on this Mac**. Up to 24 board setups
  are stored locally, separately from preflop setups. **Copy board
  setup** puts the full hand and settings on the clipboard.
* Return to the preflop table and open **Setups → Open board**. Review
  a saved board or paste setup text, then choose **Rebuild line**.
  Rebuilding calculates the strategies again. It does not restore
  practice answers or a live solve.

## Use the Rust example

From the project directory, run the six-seat example, the two-seat
version or a five-flop exercise. The last line writes the setup to a
new file when the destination is free. You can paste its contents into
**Open board**.

```sh
cargo run --release --locked --example linked_board -- demo
cargo run --release --locked --example linked_board -- duel
cargo run --release --locked --example linked_board -- practice
(set -C && cargo run --release --locked --example linked_board -- copy > my-board.json)
```

The example also accepts `open my-board.json 4` for a replay with
four workers. For measured differences between rules, budgets and
betting histories see [the comparison guide](board-methods.md).
