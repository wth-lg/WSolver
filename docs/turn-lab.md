# Play the turn with the river still to come

Choose **Turn lab** on Home. You have K♣ Q♦ on Q♠ 8♥ 3♣ 4♠. You hold
top pair. Should you bet half the pot or check and let the other player
act? Try the same hand twice.

Both examples use the classic red and black deck by default. A **bb** is
a big blind. Money in the middle belongs to the pot. The **effective
stack** is how much each player can still risk against the other.

## Start with the large pot

1. Choose **Open 4-bet pot**. Six players started. Four folded before
   the flop. You called a raise to 24 bb from the big blind, then
   checked and called 24.5 bb on the flop. The other live player acts
   after you.
2. Look at the numbers before training. You have each put in 48.5 bb
   and have 51.5 bb left. Another 0.5 bb came from the folded small
   blind. There is **97.5 bb in play**.
3. Leave the half-pot bet with one raise on both streets. Check
   **Training memory**. This setup needs 563.8 MiB for the numerical
   arrays. With the default limit of 8192 MiB, choose **Solve both**.
4. Open **Local gap** to see how much either player could gain against
   the other. At 64 rounds with DCFR+ the local gap is 0.06941% of
   this pot. Return with **Back to prices**.

The example hand checks more than 99.99% of the time. These are the
prices if you choose a move, then follow the calculated strategies.

| Move | Net bb | From here bb | Loss bb |
| --- | ---: | ---: | ---: |
| Check | −2.9421 | +45.5579 | 0.0000 |
| Bet 49 bb | −6.0853 | +42.4147 | 3.1432 |

How can a check be worth a positive amount and still show a negative
net? The 48.5 bb you put in earlier is already gone. Checking earns
45.5579 bb on average from this point, so the entire hand is down
2.9421 bb. Both prices give the same choice. **Loss** is how much
worse a move is than the highest price for that hand. It compares
the moves shown here with the same later play.

### Make it a practice question

Choose **Browse hands → Filter hands → Top pair**. This spot has
108 hands in that group. **Practice group** asks up to five questions,
drawing from hands that reached the decision. The first question
hides the prices. Press a move number or click it to see what the
other choices were worth. Escape takes you back to the prices.

Try **1** to check, then **2** for a 49 bb bet by the other player.
The pot now shows **146.5 bb in play**. You may fold, call 49 bb or
raise to 51.5 bb. The last move uses every chip you have left.
Choose **Practice here** for hands facing this specific bet. In the
first example, calling with A♦ J♣ costs **7.3854 bb** relative to
folding. You can practice even if a move leading here was rare.

### Change one assumption

Go back to the first turn decision. Under **Compare solves**, leave
the method and earlier actions alone and choose **Change river**,
then **Run comparison**. In the second game the players must check
through on the river. The advantage of checking K♣ Q♦ on the turn
shrinks from 3.1432 bb to 0.6962 bb. The river is still unknown in
both games. What changed is whether you can bet after it arrives.

Use **All methods → Run all nine** in the method comparison to test
a different question. All nine methods now face exactly the same bets. A smaller
gap at the same round limit gives a closer fit for this particular
game. Read the [method study](turn-methods.md) before treating that
result as a general recommendation.

## Try the small pot

From the examples, choose **Open small pot → Solve both**. Only two
players were dealt cards. The flop checked through. The pot is 5 bb
and you have 97.5 bb left. With far more room to bet later, would
you still check top pair every time?

In this 64-round result, K♣ Q♦ bets 2.5 bb at **85.01%**. Checking
is worth +8.1326 bb from here, betting +8.1170 bb. The difference is
only 0.0156 bb. The local gap is **0.63650%** of the pot, roughly
0.032 bb for the game. Frequency alone is a weak reason to prefer
one move here. Try more rounds. The gap for the whole game does
not set an error bound on a particular hand.

Select **1** twice to check through. Choose **Compare rivers**.
The first view shows **48 rivers** because it averages across
compatible hands. Choose **Example hand** to see **46 rivers**.
The two cards in your hand cannot be dealt again. Inspect J♦.
K♣ Q♦ bets 99.04% of the time on that card. The full range bets
28.33%. The same board can call for a different plan with another
hand.

**Card chance** is the probability of that river after the chosen
actions. The opponents' ranges and the cards folded earlier can
make two otherwise legal rivers unequally likely. **Undo move**
steps back through the played line without training again.

## Try your own board

Choose **More boards** to see 17 board textures. Select **Single
raise** or **4-bet pot**, then **Both check** or **Bet and call**.
The number beside the pot identifies one of 68 terminal cases.
**Edit cards** lets you replace the flop, turn and example hand
one card at a time. Click a card at the top or use the arrow keys.
Pick a free card from the deck. **Use cards** keeps the changes.
**Cancel** discards them. **Preset boards** restores the earlier
board selection. Choose **Use this turn** to inspect the cost.

Changing the example hand selects a hand to look at. The calculation
still uses both ranges. If you want to change how players reached the
turn, start in [Deep preflop](after-preflop.md), finish a flop round
with two players still able to act and choose the turn card. Use
**Turn + river** to price both remaining streets together.

### Choose bets and limits

**Turn bets** sets bet sizes and raises on this street. **River bets**
can match them, use a separate menu, allow one bet or require a
checkdown. The example uses 0.5 bb chip units. A 25% bet into a
5 bb pot rounds to 1.5 bb. Choosing 75% gives 4 bb. A stack limit
can reduce the number of distinct options.

The solver counts the arrays it needs before allocating them. With
only two players dealt, the engine can skip the folded-card matrices.
If nobody can bet on the river, **Cache showdowns** trades some memory
for repeated use of the same final hand comparisons. The app, system
and other open studies also use memory. Leave room for them.

In **Solve settings**, **Use 564 MiB** sets the smallest whole MiB
allowance for the large example. At 563 MiB, the estimate is over
budget and **Solve both** is unavailable. The heads-up example needs
270 MiB with its starting settings. The preset buttons go up to
**8 GiB**. Check again after changing bets or the worker count.

Choose a round limit and optionally a local
gap goal. WSolver checks a goal every eight rounds and at the limit.
In the large example, a 0.1% goal stops with a 0.08903% gap. Use
**Local gap → Gap by round** to inspect the checkpoints. Some rounds
give a larger gap than the round before.

After solving, **Edit setup** keeps your old result while you change
the bets or training options. The displayed budget includes retained
arrays. **Replace solve** starts the new strategies from scratch and
reuses the original card work. **Stop and return** restores your
previous result and the move you were viewing.

## Save a turn

From the setup, choose **Save**, enter a name and press **Save on
this Mac**. Reopen it under **Saved turns**. This library lives in
`~/Library/Application Support/WSolver/Turn setups/turns.json`.
You can rename and remove entries there. For a portable copy, choose
**Copy setup**. In Turn lab, use **Open setup**, paste the text,
press **Check setup**, then **Open turn**.

These files keep the public history, example hand, game options and
training settings. Reopening rebuilds the earlier distributions locally.
The file omits the full trained strategy and later river card.

### Try the terminal

From the source directory, use the [Rust example](../examples/linked_board.rs).

```sh
cargo build --locked --release --example linked_board
target/release/examples/linked_board joint copy demo > turn.json
target/release/examples/linked_board joint check turn.json
target/release/examples/linked_board joint open turn.json
```

The check validates the public input without training. Opening checks
private support and memory, rebuilds the earlier play and solves the
specified turn. Replace `demo` with `duel` to repeat the smaller example.

## What stays fixed

This is a heads-up hold’em turn and river game without rake. Two to
six people may have started. Earlier preflop and flop strategies
supply the ranges and payments. The engine accounts for the players
who folded. Turn decisions can anticipate river play while the card
is still hidden. The solve cannot revise earlier decisions. For more
on that boundary, see [what a result tells you](README.md).
