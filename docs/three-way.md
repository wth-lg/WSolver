# Study a three-way pot

Press **⌘K**, type **three-way study** and press Return. The same workspace
is under **Tools → Three-way → Three-way study**. Leave **Flop** selected
and choose **Solve study**. This is a three-player no-limit Hold’em cash
game with a 10 big blind (bb) pot and no rake. Every player starts with
two possible hands. You can change any of them.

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
32 workers, 100,000 rounds and 4,096 MiB. The checks also limit ranking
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
  enumerate the legal deals and runouts. A sampling experiment would need
  a separate accuracy check on the full game.

GTO Wizard documents [automatic three-way sizing and ICM](https://blog.gtowizard.com/custom-solutions-upgrade-and-easier-preflop-icm-setup/)
and its own [benchmark procedure](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/).
This local tool uses player-specified sizes and chip payoffs. The games,
budgets and measurements differ. The times above describe WSolver alone.
