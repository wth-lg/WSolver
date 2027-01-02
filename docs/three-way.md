# Study a three-way pot

Press **⌘K**, type **three-way study** and press Return. The same workspace
is under **Tools → Three-way → Three-way study**. Leave **Flop** selected
and choose **Solve study**. This is a three-player no-limit Hold’em cash
game with a 10 big blind (bb) pot and no rake. Every player starts with
two possible hands. You can change any of them.

## Compare two methods

Try the [accuracy lesson](three-methods.md) to see why two methods can
meet their goals and play the same pair of queens differently. From
**Explore hand**, choose **Compare methods** to repeat the experiment on
your own decision. Try **Compare actions → Compare hands** for prices.

## Keep one bet size

Try [Sizing lesson](three-sizes.md) to see why a small river bet can
disappear when all-in raises are allowed. Choose **Force 3 bb** to see
which hands bluff and what the first player can call with. To compare
bets in your own study, choose **Explore hand → Compare sizes**.

## Compare the same hand on two boards

Choose **All-in lesson → Solve both** from the setup. The turn has
48 possible rivers. On the flop, 1,176 final pairs can appear before
accounting for the players’ cards. **Change hand** keeps the same two
solutions. **See changes** shows which hands shove more often on each
board. [Walk through both decisions](all-ins.md) or [compare the nine
methods](all-ins.md#which-method-reached-the-goal-first). For the same
hand after two calls, choose **If both call** and [compare turn and
river cards](runouts.md).

## Try every hand on the river

Choose **All hands** to give each player every legal two-card hand.
On **3♥ Q♣ 9♦ T♣ 5♠**, Seat 1 can check, bet 3 bb into 11 bb or
go all-in for 17 bb. The other stacks are 9 bb and 23 bb. Seat 3 is
on the button. Which of the three hands on screen bets **3 bb** most
often? Pick one and choose **Solve study**. You can also skip the guess.

| Seat 1 holds | Hand on this board | Bets 3 bb | Net after betting 3 bb | Net after checking |
| --- | --- | ---: | ---: | ---: |
| K♥ J♦ | King-high straight | 7.908% | +16.969 bb | +17.136 bb |
| A♠ 2♦ | Ace high | 2.558% | −0.109 bb | +0.442 bb |
| Q♥ J♥ | Pair of queens | 86.635% | +7.431 bb | +7.104 bb |

**The pair bets small most often.** The straight can still raise if
another player bets. The pair can get calls from weaker hands. The
numbers show the value of each choice if everyone follows the computed
strategy afterward. They do not identify a unique reason for the bet.
This is an exercise with deliberately unrestricted ranges. Actual
river ranges depend on how everyone played the earlier streets.

Select any of the three results to check the move values. **Summary**
opens the comparison across seats. If you skipped the guess, you start
at this comparison. Look for **0.464%** at round **225**. The largest gain
is about **0.051 bb** out of the 11 bb starting pot.

### Find a hand in the map

1. Choose **Explore hand → Range map**. The diagonal holds pairs. Above
   it the two cards share a suit, marked `s`. Below it their suits
   differ, marked `o`. Click a square or move with the arrow keys.
2. Choose **QQ**. With Q♣ on the board, only three queens remain. They
   form three pairs. Choose **QJs** and open Q♥ J♥ to compare its
   moves. **Back to map** returns to the same square.
3. Choose **AKo**. The twelve combinations make up **1.110%** of the
   starting range. The colored strip shows the mix of moves. The
   percentages beside the action names use the chance of holding each
   combination here. A combination that never reaches this decision
   contributes zero. An empty square has no matching legal combination.
4. Choose **Back to play → Bet 3 bb → Range map**. Now Seat 2 holds
   AKo **1.157%** of the time and folds it **92.898%** of the time.
   Each seat sees the same board and a different decision.

## What if Seat 2 folds too often?

In the **All hands** example, choose **Solve study**. From the result,
choose **Try a lock**. Seat 1 has bet 3 bb. Seat 2 originally folded
**63.699%** of the time facing this bet. Try making Seat 2 fold
**75% with every hand**, even pocket aces. A strategy lock fixes
a percentage for the hands you choose at one decision.

Leave the other three actions on **Auto**. The solver can divide the
remaining 25% differently for each hand. Who gains more from this
change, the original bettor or the player on the button?

Choose **Solve & compare**. All three players adjust. Read the changes
in big blinds from the start of the river.

| Player | Before | After | Change |
| --- | ---: | ---: | ---: |
| Seat 1 | +3.517 | +4.370 | +0.853 |
| Seat 2 | +3.665 | +1.804 | −1.861 |
| Seat 3, button | +3.817 | +4.826 | +1.008 |

**Seat 3 gains the most in this example.** The three changes balance
because the players split the same 11 bb pot with no rake. Both solves
used PDCFR+ and the same stopping target. The largest gain for any player
was **0.464% of the pot at round 225** before and **0.499% at round 100**
after. Each calculation respects the locks in its own study.

Choose **Moves**. Seat 1 now bets 3 bb much more often. Seat 2 faces
this decision **68.395%** of the time, up from **9.676%**. The action
rates below apply only when the bet occurs.

| Seat 2’s response | Before | After | Change in percentage points |
| --- | ---: | ---: | ---: |
| Fold | 63.699% | 75.000% | +11.301 |
| Call 3 bb | 15.435% | 18.716% | +3.282 |
| Raise to 7.5 bb | 5.683% | 1.157% | −4.526 |
| Raise to 9 bb | 15.183% | 5.127% | −10.056 |

The changes use unrounded values. Each hand contributes in proportion
to how often it reaches the decision. A dash means the selected hands
never get there or have no compatible deals.

### Which number measures the cost of the lock?

Choose **Summary**. Now keep both opponents’ strategies fixed at their
values from the second solve. Seat 2 earns **+1.804 bb** on average.
Playing the best possible reply while still folding every hand 75% of
the time at this decision would earn **+1.832 bb**. The increase is
**0.029 bb** using unrounded values.

**Extra if free** asks how much more Seat 2 could earn by dropping its
locks while the opponents keep these same strategies. The unrestricted
reply earns **+3.917 bb**, another **2.084 bb**. The other seats have no
locks, so their extra is zero. This unilateral change differs from
the **1.861 bb** that Seat 2 lost when everyone adjusted. Choose
**Compare** to return to the two solves.

### Choose your own hands and rates

1. Start with a fresh **All hands → Solve study → Explore hand**. Choose
   **Bet 3 bb → Lock range** for all of Seat 2’s hands. To select just a
   few hands, choose **See hands** instead. Enter `QhJh`, choose
   **Show hand → Lock moves** and switch between one hand, all QJs,
   top pair and the whole range. The count excludes hands that already
   have a lock here.
2. Enter a percentage such as `70.25` beside **Fold**. **0%** rules a
   move out. **100%** leaves no room for other moves. **Auto** releases a
   percentage. One Auto move gets the entire remainder. With multiple
   Auto moves, the solver chooses a split. Use **Cancel** to return to
   the same cards with the earlier solution intact.
3. Choose **Review setup → Check setup → Use setup → Solve study**.
   Choose **Compare** when you added just one lock. Changing another
   setting such as the pot removes that comparison. Only the small
   summary of the previous result stays in memory.
4. In **Explore hand → Bet 3 bb → Range map**, gold outlines mark hands
   that have a lock. Select one to see the fixed rates. **As played**
   tries the indicated move once and follows the saved policy afterward.
   **Best later** also lets that seat drop its locks on later moves.
   Practice skips a hand when its current action rates are restricted.

To change an existing lock, choose **Back to setup → Edit setup** and
open the gold lock button. **Edit rates → Use rates → Apply edits**
stages changes. **Remove lock** marks one rule for removal. Confirm the
count and check the setup again. Save a copy in **Saved setups** to
keep the rules across launches. The comparison itself lasts only in
the current workspace. If you change a board or price, review any
rules that are no longer valid.

### How a lock enters CFR

The [study file](../examples/three-study-locked.json) holds the ordered
board, a list of public moves, one-based seat number, selected hands
and complete action menu. `3bb` means a total commitment on this street.
A `fixed_bp` of `7500` means 75.00%. Use `null` for Auto. The example
binds 1,081 private rows using 34,592 additional bytes for those entries.
An ordinary study can omit `locks`. The solver checks the board, previous
actions, seat and full price menu before it attaches a rule. Two rules
cannot cover the same hand at the same decision.

For fixed probabilities p and remaining probability r, each still-open
move j represents a legal mixture. Its value is the sum of the fixed
moves’ probability-weighted values plus r times the value of j.
For example, if a fold is worth zero and a call is worth 8 bb, the
mixture of 75% folds and 25% calls earns 2 bb. CFR can compare this
mixture with putting the same remaining 25% on a raise. This gives
the [update](../src/three/physical/sweep/restricted.rs) and the
[best reply](../src/three/physical/lock.rs) the same choices. The rule
also holds on hands with zero reach. All nine schedules use this
transformation. The kept measurements respect every rule. In
`result.unlocked`, each player in turn can change their whole strategy
while the other two keep theirs.

GTO Wizard describes both [nodelocking](https://help.gtowizard.com/how-to-use-nodelocking/)
and [frequency locking](https://blog.gtowizard.com/announcing_frequency_locking_2_0/).
These constraints answer different questions. Asking a whole range to
fold 75% *on average* allows some hands to call every time and others
to fold every time. WSolver fixes each selected hand separately here.
An aggregate constraint couples decisions across hands. See
[Davis, Waugh and Bowling](https://arxiv.org/abs/1809.07893) for a
more general approach to constrained games.

## Paint a range and solve again

Keep the **All hands** board and prices from the first exercise. What
happens to Q♥ J♥ when Seat 1 arrives with top pairs and straights only?
Give each top pair twice the starting weight of a straight. Leave the
other two players unchanged.

1. From **All hands**, choose **Edit setup**. If you just solved the
   example, return to **Summary → Back to setup** first.
2. Choose **Paint range** beside Seat 1, then **Clear live → Groups**.
   In **Made**, choose **Straight**, select **50%**, then choose
   **Set 32 hands to 50%**. Gold outlines mark the matching squares.
3. Select **Pairs → Top pair → 100% → Set 96 hands to 100%**. Choose
   **Done**. The painter shows **128 of 1081 live hands**. The 96 pairs
   plus 32 half-weight straights count like **112** full hands.
4. Choose **Use range → Check setup**. Look for **114,428,160** legal
   deals. Choose **Use setup**. The table shows **11.84%** because 128
   of 1,081 hands are included. The painter shows **10.36%** after
   weighting. A starting weight describes how often a hand arrives.
   You still need to solve to learn how often it bets.
5. Choose **Solve study → Explore hand → Range map → QJs**. Open
   **Q♥ J♥**. Check the **Frequency** and **As played** columns.

| Seat 1 starts with | Check | Bet 3 bb | Net after checking | Net after betting 3 bb |
| --- | ---: | ---: | ---: | ---: |
| Every hand | 12.762% | 86.635% | +7.104 bb | +7.431 bb |
| Top pairs and half-weight straights | 99.986% | 0.014% | +6.731 bb | +6.348 bb |

With the narrower range, checking Q♥ J♥ earned about 0.38 bb more
than betting 3 bb against the computed opponents. All three players
adapted to the new range. The result describes these two games and
their available bets. It does not give a universal rule for top pair.
The second study kept round **275**, with the largest single-player
gain at **0.400%** of the starting pot.

To repeat the example, open **Saved setups → Copy or paste** and paste
[the exported setup](../examples/three-study-painted.json). Choose
**Review paste → Check setup → Use setup**. Or run from a checkout.

```sh
cargo run --release --locked -- three-study examples/three-study-painted.json
```

### Adjust one hand

Select a square in **Paint range**. Drag to paint several classes or
choose **Edit suits** to change one exact hand. Choose the weight first,
then the hand. **Undo** reverses a whole stroke. The keyboard also
works. Move with the arrows and press Return to paint. A weight of zero
removes a hand. Where groups overlap, the last change wins.

**Clear live** affects only cards available on this board. In this
exercise **Full text** shows 373 starting hands, 128 available and 245
blocked. Those 245 keep their old weights in case you change the board.
To remove the hidden hands too, clear the seat’s text
before opening **Paint range**. Use **Full text** for precise decimals
or a long paste. **Cancel** discards that edit.

### Preview a blocker

Choose the **Flop** example, then **Edit setup → Pick cards**.
Seat 1 holds either Q♥ J♥ or A♠ 5♠. Choose A♠ as the turn. Point to Q♥
or use the arrow keys to highlight it. **With Qh** shows zero for Seat 1.
Both hands would be impossible. Choose Q♥, select A♠ in the turn slot
and highlight 2♣. This change restores A♠ 5♠ without moving the river.
Choose 2♣, then **Use board → Check setup**. Look for **4** legal deals.

The deck shows the effect on each seat separately. **Check setup**
also removes deals in which two players need the same card. Starting
from a later street removes earlier betting menus when you accept
the checked setup. **Classic** shows red hearts and diamonds and black
clubs and spades. **Four colors** is optional.

## Try one hand

1. Look for **Largest gain**. With the example settings it is about **0.351%**
   of the pot after 80 rounds. One player could improve by about 0.035 bb
   if the other two kept playing the same way. The percentage applies to
   the whole strategy from the beginning of this study.
2. Choose **Explore hand**. The flop is Q♠ 9♠ 4♦. Seat 1 acts first.
   Choose **Check**, then **See hands**. Find 9♦9♣ by entering `9c9d`
   in either order. If it is already in view, look at the two action rows.
3. This player has a set. **Bet 5 bb** gets about **62.132%** of the play
   with these cards. Read across the row. **As played** is **+12.678 bb**.
   **Best later** is **+12.684 bb**. Both assume you bet now. Only the
   second lets this player change future decisions against the same opponents.
   A check has a slightly lower value with future play fixed, yet a higher
   value with improved future play.
4. Return to **Range view** and choose **Try a hand**. You see only your
   cards, the public situation and the legal moves. Click a move or use its
   number. Feedback compares your choice with the highest **As played**
   value for those exact cards. A rarely played move can still be close.
   **Review this hand** opens its prices. Each new draw uses the current
   range weights and can repeat a hand. This exercise has no permanent score.
5. Return to the range and check with seats 2 and 3. Pick a turn from the
   deck, or type `6c`, then choose **Deal card**. Use **Back** to change
   that card and **Restart** to replay from the flop without another solve.

A hand’s **share** answers how often that player has those cards here.
An action’s **frequency** answers how often the player takes that action
with them. **Mix EV** averages the action values using those frequencies.
The range screen averages across hands as well. Inspecting a hand leaves
the range intact when you go back.

**Net** counts money won or lost relative to the stacks at study entry.
The initial pot is available to win. The three average net values together
equal that pot, apart from rounding. A seat’s **Best reply** changes all
of its decisions, subject to what it can know when it acts. Each seat
gets its own separate calculation. You cannot add all three replies to
predict a payout. **Gain** is the reply value minus the seat’s average.
The largest of these three gains, divided by the initial pot, is the
stopping measurement.

## Change the setup

Use **Summary → Back to setup → Edit setup**. Try these changes one at a time.

- Under **Players**, replace the first range with `QhJh`. If all three
  players check, only 47 different turn cards remain possible. Neither
  Q♥ nor J♥ can come off the deck, even on a different line where seat 1
  folds. The simulator removes all six private cards in every deal. The
  other players’ cards vary, which is why more than 43 cards can appear
  in the picker. The percentages include the effect of earlier actions.
- `all` includes every available hand. Use `all, 22:0, KQo:0.5` to
  remove pocket twos and give offsuit king-queen half weight. Put
  overrides after `all`. Only combinations that avoid the board can play.
- Try a range such as `AA,AKs,9cTc:0.5`. The half weight applies before
  removing collisions with other cards. Use clockwise seat numbers 1–3.
  First action passes to the next eligible seat after the button. Enter
  stacks **behind** and a common starting pot. Zero behind means all-in.
  Later all-ins can create side pots. You cannot enter an existing side pot.
- In **Bet sizes**, try `50%, 75% | 2=33% / 2.5x, all-in`. Seats 1 and 3
  can open for half or three quarters of the pot. Seat 2 can open for a
  third. The slash introduces the next raise level. `2.5x` multiplies the
  current street price. A percentage raise adds a fraction of the pot
  **after** the call. `3bb` sets a total for that street. `-` removes a
  menu and a blank street checks through. Stack caps and minimum raises
  can change or merge prices. There are up to four sizes plus all-in per
  menu and eight levels per street.
- In **Solver**, set a target as a percentage of the starting pot. Zero
  turns off target stopping. The solver measures after round one, at the
  chosen interval and at the end. A time limit is soft. A running pass
  or check can take the total past it. WSolver retains the measured
  strategy that leaves the smallest gain for the player who can improve most, even if the last check is worse.
- Choose **Check setup**. If the estimate is too high, start on a later
  street, reduce the number of sizes or narrow the ranges. Changing a range
  or removing a price changes the game. Fewer workers can reduce scratch
  memory while preserving the same game. Choose **Use setup** to apply.

An unavailable card cannot occur with these ranges. A physically possible
line may also be unplayed by the strategy. In that case there is no
conditional range or draw frequency. One hand may still have action prices
if compatible opponents can get there. A dash means data is unavailable.

## Save or exchange the settings

Choose **Saved setups**, name the current setup and select **Save a copy**.
There are 32 slots with a combined 2 MiB limit in this Mac account.
**Review** opens a saved copy in the editor. **Cancel** leaves your
current setup alone. Save again under a new name to keep a variation.
Run a new solve to regenerate the strategy.

**Copy or paste → Copy JSON** includes every player’s range, cards, bet
sizes and solver settings. Share only with someone who should see those
details. The saved name and the computed strategy stay out of the copy.
Paste a setup in the right panel, choose **Review paste**, check it and
decide whether to apply it. Files and pastes use the same 1 MiB input limit.

## Run from a checkout

The [flop](../examples/three-study.json), [turn](../examples/three-study-turn.json)
and [river](../examples/three-study-river.json) files start with Stock.
The desktop examples start with PDCFR+. To repeat the lesson above exactly,
save the app’s JSON as `flop.json`, or change the flop file’s `method` to
`pdcfr-plus` in a copy.

```sh
cargo build --locked --release
target/release/wsolver three-study flop.json --estimate
target/release/wsolver three-study flop.json
target/release/wsolver three-study flop.json --at 1 "Qs 9s 4d"
target/release/wsolver three-study examples/three-study-turn.json --compare
target/release/wsolver three-study examples/three-study-wide.json --estimate
target/release/wsolver three-study examples/three-study-wide.json --compare
target/release/wsolver three-study examples/three-study-wide.json --at 2 "3h Qc 9d Tc 5s"
target/release/wsolver three-study examples/three-study-locked.json --estimate
target/release/wsolver three-study examples/three-study-locked.json --at 2 "3h Qc 9d Tc 5s"
target/release/wsolver three-study examples/three-study-locked.json --compare
```

Pass `-` for standard input. Start at node zero and follow the `child`
number in an action. Supply the exact board in deal order, including the
starting cards. Each command trains from scratch. The array positions
in a hand’s `policy`, `after_bb` and `best_follow_up_bb` match the order of
`actions`. The app also offers a next-card picker and terminal payout view.
The CLI’s `--at` option selects a decision. In `--compare`, an estimate
with `fits: false` explains why a method has no result.

## Why there are nine choices

PDCFR+ met the 0.5% target most often on these examples. Stock needs
less memory. Here is what each method achieved on the same nine small
games on an Apple M3 Max, with up to six workers and 512 MiB per solve.
Run the [benchmark](../examples/three_methods.rs) from the checkout with

```sh
cargo run --locked --release --example three_methods -- 3 > three.csv
```

Each game allowed 80 rounds, with checks after round one, every ten
rounds and at the end. Reaching the goal ended a run early. The order
rotated across three repetitions. All 243 runs agreed with their repeats
on quality, selected round and stopping reason. Count a game only once.
The median and worst columns use the retained strategy’s largest gain as
a percentage of that game’s pot. **Last worse** counts games where the
last check was worse than the retained one by over 0.00000001 percentage
points. **Total ms** sums the nine median elapsed times including setup.
It mixes successes and misses, so compare quality first.

| Method | Targets out of 9 | Median | Worst | Last worse | Total ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| PDCFR+ | 6 | 0.47696% | 2.33055% | 0 | 1577.214 |
| Half | 4 | 0.58813% | 2.84951% | 0 | 1631.177 |
| PCFR+ | 3 | 0.59174% | 3.40264% | 1 | 1635.171 |
| CFR+ | 2 | 1.46883% | 6.33492% | 1 | 1743.810 |
| Stock | 1 | 1.35468% | 6.38438% | 0 | 1698.237 |
| DCFR | 1 | 1.68013% | 5.84331% | 1 | 1645.138 |
| DCFR+ | 1 | 0.91177% | 5.18080% | 3 | 1661.905 |
| HS-15 | 1 | 1.76909% | 6.50796% | 3 | 1600.420 |
| HS-30 | 1 | 2.99552% | 14.70867% | 5 | 1605.695 |

On the example flop PDCFR+ took a median **564.933 ms** including setup,
using an estimated **54.3 MiB** against Stock’s **43.8 MiB**. The paired
flop, the example river and the flush river missed the PDCFR+ goal.
There are only eight legal private deals on the first flop. The sample
river has 459. These are small teaching games. Test your own spot with
`--compare` and check the [update rules](cfr-research.md) before drawing
a conclusion about other formats.

## Which method finished first on full rivers?

Keep **PDCFR+** as a starting point. PCFR+, PDCFR+ and Half hit the
target on all nine full rivers. Their median times differed by only
5 ms. PDCFR+ was quickest on six boards and had the most hits in the
[smaller study](#why-there-are-nine-choices). On the guided river,
Half and PCFR+ were about 70 ms faster. It is worth trying both.

Use the [All hands setup](../examples/three-study-wide.json), with
six workers and a 128 MiB solver budget. The solver checks the first
round, every 25 rounds and the end of the run. Stop when the largest
gain falls to 0.5% of the pot or below, or after 600 rounds. Only the
five board cards change between games. These nine deliberately varied
boards include a straight, a full house and a five-card flush. These examples
stress the solver. They cannot represent how often the situations occur.

The [results file](three-rivers.csv) includes the exact boards, all three
timings for each method and game, the retained and last measurements,
and every seat’s average and best reply. All 243 runs on the M3 Max
matched their repeats on payoffs, stop reason and retained round.
The methods ran in a fixed order in each `--compare` run. Timing includes
game preparation and training. The computer was also used for development.
Treat small time differences as noise.

- **Hits** counts boards where the method reached the target.
- **First** counts boards with the lowest median time among methods that
  hit the target. The **ms** column is the median of the nine per-board
  medians, including misses.
- **Worst** is the highest retained gain across the nine boards. The last
  three columns refer only to the guided river above.

| Method | Hits | First | ms | Worst | Example rounds | Example ms | Example gain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stock | 8/9 | 0 | 1161 | 0.706% | 375 | 1116 | 0.458% |
| HS-15 | 8/9 | 0 | 1219 | 0.814% | 350 | 1062 | 0.455% |
| HS-30 | 7/9 | 0 | 1412 | 1.630% | 375 | 1141 | 0.497% |
| CFR+ | 8/9 | 0 | 1257 | 0.685% | 325 | 982 | 0.485% |
| DCFR+ | 8/9 | 0 | 1052 | 0.595% | 275 | 844 | 0.489% |
| DCFR | 8/9 | 0 | 1366 | 0.604% | 425 | 1264 | 0.489% |
| PCFR+ | 9/9 | 1 | 666 | 0.485% | 200 | 609 | 0.484% |
| PDCFR+ | 9/9 | 6 | 671 | 0.495% | 225 | 680 | 0.464% |
| Half | 9/9 | 2 | 670 | 0.492% | 200 | 608 | 0.492% |

On **6♥ 7♥ 8♠ 9♠ T♦**, PDCFR+ and PCFR+ reached the target at round
150 and Half at 175. All six other methods missed it. HS-30 kept round
550 at **1.630%**. At round 600 its gain had risen to **1.958%**. This
is why the app keeps the best measured average. The other miss was
HS-30 on the all-club board.

To repeat a row, change the `board` in a copy of the setup and use
`three-study FILE --compare`. Keep the same round limit. Some methods
use that limit when choosing how to discount earlier work.

## How nearly a billion deals fit on a Mac

After the board there are 47 cards left. Seat 1 has 1,081 hands,
Seat 2 has 990 that avoid the first hand, and Seat 3 has 903 that
avoid both. Their product is **966,381,570** private deals. Each seat
can still hold any of the 1,081 hands before the other cards are known.

**Check setup** shows 71,346 strategy rows for this example. Each
row describes one holding at one choice of actions. Visiting all 91
endings by private deal would take **87,940,722,870** visits per pass.
The rank evaluator instead visits **295,113** hand positions across all
three seats. These units have different costs. Dividing the counts
would overstate the speedup.

For small ranges WSolver can visit each deal. For broad ranges it
[sorts the hands by strength](../src/three/physical/showdown.rs) and
combines the two opponents' weights. First remove all hands sharing a
card with the hand being priced. Multiply the remaining weight sums.
For each card, subtract the product of the two weights using that card.
That removes incompatible opponents. Identical hands got subtracted
twice, so [add their common weight product back once](../src/three/physical/mass.rs).
The solver can repeat this count for weaker hands and ties to price
each pot, including side pots. It keeps folded cards out of the deck.

The [public tree and rank ordering](https://ijcai.org/proceedings/2011/54)
and [parallel hand scans](https://arxiv.org/html/2605.19928v1)
motivate this approach. Two opposing ranges need the additional
overlap correction above. The implementation evaluates the specified
cards and payoffs without sampling. The strategy is still an estimate
from a finite number of rounds.

### Choose a worker limit

On the same M3 Max, the example took about **3.33 s** with one worker,
**0.67 s** with six and **0.42 s** with twelve, including setup and
best replies. All 168,636 strategy entries matched bit for bit for 1,
2, 4, 6, 12 and 32 workers. A private Rust thread pool divides betting
lines into independent groups and adds results in the original action
order. Earlier streets can divide the next cards among workers.

The solver estimates **6.3 MiB** with one worker and **40.9 MiB** with
six, including worker stacks and reserved work buffers. With a 7 MiB
limit it uses one worker for this river. With a 6 MiB limit it asks for
more memory. Leave additional room for the app and operating system.
A later street can fit even if the same ranges exceed the limits on a
flop. Changing streets, ranges or allowed bets changes the game.

## What this solve covers

There are 43 possible turns and 42 remaining rivers **per private deal**
on a flop. A player sees the public sequence and their own hand, so
a single decision must combine many hidden deals. The [Rust engine](../src/three/physical.rs)
stores one strategy row per visible history and holding. It preserves the
order of turn and river for play and can reuse a final hand ranking if
those two cards arrive in reverse. After all-ins it averages the remaining
runouts. A fold leaves the private cards out of the deck. For the betting
rules see the [Poker TDA rules](https://www.pokertda.com/view-poker-tda-rules/),
in particular rules 21, 23, 45 and 49. Chips here use 0.01 bb units.

The guided flop needs 1,368,912 strategy entries. The turn example has
18 deals but just 30,033 entries. Additional streets multiply the public
histories. The app quotes solver buffers, so leave room for the interface,
allocator and operating system. Limits include 262,144 betting nodes,
32 workers, 100,000 rounds and 8,192 MiB. The checks also limit ranking
comparisons, runout work and visits in one pass to 500 million each.
Broad ranges with many actions can exceed these limits.

[Multiplayer regret research](https://arxiv.org/abs/1305.0034) explains
why the usual two-player zero-sum guarantee does not extend to independent
play by three people. WSolver trains with simultaneous updates and measures
each player’s best reply to the other two fixed strategies. The
[OpenSpiel implementation](https://github.com/google-deepmind/open_spiel/blob/master/open_spiel/python/algorithms/exploitability.py)
also computes unilateral improvements. Its NashConv **sums** them. This
screen reports the **maximum**. A small gain applies only to this tree,
these ranges and this starting board. It cannot tell you what happens if
you add a missing raise.

Three research directions are worth separating.

- [General-sum strategy certificates](https://arxiv.org/abs/2610.29300)
  may reduce the cost of selecting a candidate. This version explicitly
  evaluates the returned average and every scheduled checkpoint.
- [Projected exploitability descent](https://arxiv.org/abs/2606.29169)
  changes the objective and uses a projection in sequence form. The
  multiplayer evidence in that paper does not establish a faster solution
  to this Hold’em tree.
- [Correlated chance sampling](https://arxiv.org/abs/2607.27035) changes
  how a sampled traversal visits chance outcomes. The present examples
  account for all legal deals and runouts. A sampling experiment would need
  a separate accuracy check on the full game.

GTO Wizard documents [automatic three-way sizing and ICM](https://blog.gtowizard.com/custom-solutions-upgrade-and-easier-preflop-icm-setup/)
and its own [benchmark procedure](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/).
This local tool uses player-specified sizes and chip payoffs. The games,
budgets and measurements differ. The times above describe WSolver alone.
