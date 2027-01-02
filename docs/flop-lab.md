# Play all three streets in Flop lab

Press **⌘K**, type **Flop lab** and press Return. You have K♣ Q♦ on
Q♠ 8♥ 3♣, top pair with a king kicker. Two players are still in the
hand. Would you bet or check? Decide before looking at the answer.

A **bb** is one big blind. The solver updates both players' strategies
on the flop, turn and river. It deals the cards in order. A flop move
can anticipate an ace on the turn, but cannot tell whether the
ace will actually come.

## Try a short exercise

1. Choose **4-bet pot**. Six players started and four folded. Two players
   each put in 24 bb. The folded small blind left 0.5 bb, so there is
   48.5 bb in the middle and each live player has 76 bb left.
2. Look at **Two possible turns**. For this first exercise, both players
   know the turn will be either 4♠ or A♠. They have yet to see which.
   Every legal river is possible. The earlier folds still affect the odds.
3. Choose **Check memory**. Compact needs 1231.1 MiB. **Resources →
   Use 1232 MiB → Back to settings** sets the smallest whole MiB
   allowance that fits. You can leave the starting limit at 8 GiB.
   Leave extra memory for the app and macOS.
4. Choose **8 · Quick → Solve all three**. The default method is DCFR+.
   **Stop and return** cancels a run. The numbers below come from
   the eight-round exercise with no early stop.

### Why does the most frequent move have a lower value?

Open **Compare moves**. Look at **This hand** and **From now**.

| Move | How often the strategy used it | Value from now | Net result |
| --- | ---: | ---: | ---: |
| Check | 29.98% | +25.9723 bb | +1.9723 bb |
| Bet 24.5 bb | 70.02% | +20.6180 bb | −3.3820 bb |

The frequency describes how the average strategy plays this hand. The price
measures what happens if you choose that move now and follow the
trained strategies afterward. Changing from **From now** to **Net result**
subtracts the same 24 bb already paid from both values. The difference
between the moves stays at 5.3543 bb.

Eight rounds leave a large **13.13785%** local gap. The solver is still
learning. A high bet frequency here does not make betting a better
choice. **Whole range** gives a different answer again. Across hands
that reach this decision, the big blind checks 45.40% and bets 54.60%.
The best single move for the entire range can differ from the best
move for an individual hand.

### Follow the same hand

Choose **Back to flop → Explore line**. The numbers beside the moves
are keyboard shortcuts. Press **1** to check as the big blind and
**1** again to check as the other player.

- Open **Compare turns → This hand**. Given the two checks and K♣ Q♦,
  the chances are **51.937%** for 4♠ and **48.063%** for A♠. Averaging
  the two rows equally would miss the card and action weights.
- With 4♠ the big blind bets this hand **17.38%** of the time. With A♠
  it bets **52.56%**. Select 4♠. Check twice again, then choose
  **Compare rivers**. All reached hands together can see 48 different
  river cards. Holding two known cards leaves up to 46.
- Pick J♦ and compare the prices or play to the end. **Backspace** takes
  back one move or card. **Exit line** returns to the flop result.

At a decision, **Browse hands** opens the range. Inspect a class, then
choose one exact holding and **Use this hand**. Each player has their
own selection. **Compare moves** switches between the selected hand
and the full reached range. **Practice here** hides the prices until
you answer. **Filter hands → Top pair → Practice group** narrows a
quiz to that group. Use **Practice flop** for five opening questions.

## Measure a closer answer

Choose **Back to settings**. In **Stop rule**, select **32** and
**0.5%**. The limit tells the solver when to stop even if it has
not reached the target. With a target, WSolver checks every eight
rounds and at the end. With no target it checks the last round only.

On the same 4-bet exercise, open **Local gap → Gap history**.
Use the arrow keys to inspect each measurement.

| Round | Local gap as a percentage of the flop pot |
| ---: | ---: |
| 8 | 13.13785% |
| 16 | 3.40298% |
| 24 | 1.63053% |
| 32 | 1.03618% |

**Limit reached** means the 0.5% goal is still open. With a looser
5% target and 128 rounds available, DCFR+ stops at round 16. The
gap is the average of the two gains available to a best response.
It covers this two-player game under the specified bets, cards and
preflop ranges. One exact hand can have a much larger error.

### Compare methods

**Compare methods** keeps the original solution. Choose a method and
run it or choose **Run remaining**. The other fits use the same game,
round limit and stop rule. They start from scratch one at a time. Confirm the comparison
allowance if needed. It includes the strategy you already have.
**Stop comparison** keeps completed rows. **Copy CSV** copies the
completed measurements. **Back to solution** restores the original
hand and strategy. See [what the nine methods measured](flop-methods.md).

## Switch to every turn

Choose **Single raise** for a 5 bb pot. Only two players were dealt in.
The button raised to 2.5 bb and the big blind called. Both have 97.5 bb
left. There are 49 possible turn cards and 48 rivers per turn before
conditioning on private hands.

- At the starting sizes, Compact needs **3279.1 MiB**. Double needs
  **4750.1 MiB**. Choose **Resources → Use 3280 MiB** for the smallest
  whole MiB Compact allowance. Compare the estimates after a size change.
- At eight rounds, K♣ Q♦ bets 2.5 bb **92.02%** of the time. The whole
  range bets **38.59%**. The gap is still **19.43315%**. Return to
  settings and try a longer run before assigning importance to a
  close price.

To change the **4-bet pot** instead, choose **Flop setup → Turn cards
→ All turns → Use turns**. Check memory again. The six-seat version
can need much more space because the folded cards affect every legal
matchup. Restricting the turn changes the game at the flop. WSolver
keeps your chosen turns when a budget is too small.

## Make your own exercise

- **More boards** offers 17 boards in both pots. **Edit cards** lets
  you choose your own flop and example hand. The example hand selects
  a row in the solution. It does not tell the other player your cards.
- In **Flop setup → Bet sizes**, choose **Add sizes** to combine up to
  three bets on each street. **Replace sizes** selects one at a time.
  Try **Match flop size** or give the turn and river separate menus.
  The two live players use the same sizes. Chip rounding and the
  remaining stack can turn several choices into one.
- **Raise sizes** allows up to two responses at one raise level per
  street. In the 4-bet exercise a quarter-pot bet costs 12 bb. A
  **2.5×** raise makes it 30 bb in total. The bettor owes another
  18 bb to call. A pot-size raise includes the call before calculating
  the extra amount. **Off** removes that street's raises. Return to
  **Opening bets → Use sizes** and review the memory estimate.
- For your own earlier line, use **Copy board setup** from Deep
  preflop. In Flop lab choose **Open setup → Use board text**, paste
  it and choose **Check setup**. Verify the preflop actions and
  flop. Opening this draft discards the later board cards and bets
  from the copy. It starts with half-pot bets and all turns.

The game starts on the flop after the earlier actions leave two live
players from two to six dealt seats. Earlier strategies supply
weighted ranges and stay fixed. This solve does not charge rake,
add tournament payouts or update those preflop decisions.

### Save a setup

Choose **Flop setup → Save setup**. Enter a name and choose
**Save on this Mac**. **Saved flops** holds up to 24 local setups.
Review the selected setup before opening. **Manage** lets you rename
or remove it. A setup stores the inputs. Reopening it rebuilds the
earlier ranges and requires a new solve to see prices.

For a text copy use **Flop setup → Copy setup**. **Open setup →
Check setup** previews a copy before **Open flop** applies it.

### Replay from a terminal

In the source folder, run the following commands. They use a new
temporary directory. The file called `demo` is the two-turn exercise.
The line checks twice, deals 4♠, checks twice, deals J♦, then bets
and calls. `flop check` calculates the memory estimate without training.

```sh
cargo build --locked --release --example linked_board
app=target/release/examples/linked_board
dir=$(mktemp -d)
"$app" flop copy demo > "$dir/demo.json"
"$app" flop check "$dir/demo.json"
"$app" flop path "$dir/demo.json" 1 1 4s 1 1 Jd 2 2
"$app" flop example 1 > "$dir/duel.json"
"$app" flop open "$dir/duel.json"
```

The default round count can differ from the eight-round exercise.
To replay your exact desktop choices, use the text from **Copy setup**.
If the turn is already known and you want to keep the flop action
fixed, see [Turn lab](turn-lab.md).
