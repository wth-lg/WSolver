# Why can a profitable shove lose money when both players call?

Press **⌘K**, type `all-in lesson`, press **Return** and choose **Solve both**.
Keep **K♥ J♦** in Seat 1. The pot is 11 big blinds (bb). Your 17 bb shove
can win immediately, face one caller or face two. Which of those outcomes
do you think is worst for king high?

## Watch the same hand four ways

| Question | Where to look | Seat 1 net |
| --- | --- | ---: |
| What if I shove on 3♥ Q♣ 9♦? | Flop shove price, including folds | +3.235 bb |
| What if both opponents call? | **If both call** on the flop | −3.301 bb |
| What if the next card is 10♣? | Pick **10♣ → See rivers** in that result | +33.258 bb |
| What if the bets happen *after* the 10♣ arrives instead? | **Both boards → If both call** on the turn | +30.728 bb |

The first price includes folds. The second keeps only deals where you shove
and both opponents call. In that group the ten of clubs arrives **2.126%**
of the time and gives you a straight. Try the nine of clubs instead.
It pairs the board and your average falls to **−10.892 bb**.

The last two rows have identical public cards and pots. The hands behind
those bets differ. In the flop game the callers committed before seeing the
turn. In the separate turn game they get to see it first. Each game starts
with all available hands. **Both boards** keeps both solutions in memory.

## Is a club good news?

1. Open **If both call** on the turn. Select **View line**. With your
   hand on this board, the shove and both calls happen on **0.865%** of
   deals, about **1 in 116**. This includes the chance that you shove.
2. Choose **Back to cards → Compare → Suits**. The 11 clubs together
   have a **23.859%** chance. Seat 1 averages **+25.870 bb** on those
   rivers. The change is **−4.858 bb** relative to +30.728 bb across
   all 46 rivers. You still expect to win money.
3. Choose **Back to grid → Filter hands → Show all hands**. Compare
   suits again. Clubs now arrive **22.214%** of the time and earn Seat 1
   **+6.525 bb** against an average of **−0.402 bb**. You are looking at
   every hand that shoves and sees both calls, including flush draws.
4. In **Cards**, sort by **Best first**, **Worst first** or **Most likely**.
   Pick a card to see it in the grid. Try **Ranks** to see the combined
   chance and net across suits. Change seats on the grid to choose which
   player sets the order and the comparison. Tab and Return also work.

**Net bb** counts winnings after subtracting what the player paid during
the study. In this no-rake example the three nets add to 11 bb before
rounding. **Change** compares against that seat’s conditional average.
**Chance** shows how often a card comes next given the bets, any observed
hands and any turn you have already selected. Each group averages its
cards in proportion to those chances.

## Follow the money

The first player bets 17 bb. Seat 2 can call only 9 bb. Seat 3 calls 17 bb.

- The main pot is **38 bb**. Each player puts in 9 bb on top of the
  starting 11 bb. All three can win it.
- Only Seats 1 and 3 can win the **16 bb** side pot. Each put in another
  8 bb. The two pots together contain **54 bb**.
- Try checking twice, then betting 23 bb and calling for 17 and 9 bb.
  The chips in front of the dealer add up to 60 bb including the starting
  pot. Seat 3 gets **6 bb** back uncalled. The same 54 bb is up for grabs.

For another line, open a single study, choose **Solve study → Explore hand**
and follow the bets. Use **Range view** if you are inspecting a hand.
**See turns** or **See rivers** appears at a contested showdown before
the river. Cards held by folded players still block future cards.

## What a hand filter does

**Filter hands** observes one player’s hand or a group such as `KJo`
after solving. The other players still act with the information they had
at the table. Editing a starting range and solving again answers a different
question. An impossible card is absent. A possible card that has no deals
left after the betting has no net to show. If the entire line has zero
probability, conditional chances are also undefined.

The flop has 49 unseen cards before accounting for any player's hand.
Fixing K♥ J♦ leaves 47 possibilities for the turn and then 46 for the
river across all compatible opposing hands. No one deal has that many
cards left in the deck. A turn and river can share one final-board
calculation in either order here because nobody can bet between them.
The report restores both orders when computing next-card chances.

## Reproduce the numbers

From the repository root, run the following commands. In a downloaded
release, skip the build and replace `target/release/wsolver` with
`WSolver.app/Contents/MacOS/wsolver` from the unzipped folder.

```sh
cargo build --release --locked
target/release/wsolver three-study examples/three-study-all-in-flop.json --runouts 14 '3h Qc 9d' --hands 1 KhJd
target/release/wsolver three-study examples/three-study-all-in-flop.json --runouts 14 '3h Qc 9d' --turn Tc --hands 1 KhJd
target/release/wsolver three-study examples/three-study-all-in-turn.json --runouts 14 '3h Qc 9d Tc' --hands 1 KhJd
target/release/wsolver three-study examples/three-study-all-in-turn.json --runouts 14 '3h Qc 9d Tc'
target/release/wsolver three-study examples/three-study-all-in-turn.json --runouts 24 '3h Qc 9d Tc'
```

Node numbers belong to these trees. Use the board visible at the end
of betting. `--turn` selects a subsequent card in the flop report.
`--hands` accepts a seat from 1 to 3 and a range without weights.
Each invocation solves once. In the app you can sort, switch seats and
select a turn without another solve.

Under `runouts`, `reach_given_board` measures the line given the original
board and any hand filter. `line_net_bb` is its average. `net_bb` includes
any selected turn, whose probability is `turn_probability`. The probabilities
in `cards` sum to 1 for a reached situation and the weighted nets reproduce
`net_bb`. `query_bytes` estimates the game, policy, result and worker
payload. It excludes application overhead. `workers` reports the parallelism
chosen within the study’s memory limit. See `result.runouts_ms` for the
separate report time.

In Rust, use `Profile::outcome_cost` before `Profile::filtered_outcomes`.
`HandFilter` uses a zero-based seat and retains the original relative
weights. `RunoutReport::next_cards` and `CardBreakdown::group` reuse
the result. Divide net ticks by 100 for bb in these files.

Read [the two action prices and stopping rule](all-ins.md) before
interpreting small differences. These are conditional expectations for
one computed strategy. The [GTO Wizard December overview](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/)
illustrates following a turn into rivers in a heads-up study. The exercise
here follows three players after all betting has ended.
