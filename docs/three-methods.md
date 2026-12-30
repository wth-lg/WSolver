# How close are two passing strategies?

You hold **Q♠ Q♥** on **3♥ Q♣ 9♦ T♣ 5♠**. You have three queens, but a
straight is possible. With 11 big blinds (bb) in the pot, you act first.
How often should you bet 3 bb? Would two ways of solving the game agree
to within five percentage points?

Press **⌘K**, type **accuracy lesson** and press Return. Pick a distance
and choose **Check my pick**. WSolver runs two different versions of
counterfactual regret minimization (CFR) on this Mac. Both have the same
choices, including checking or moving all-in. Everyone starts with every
possible hand. The three stacks are 17, 9 and 23 bb, in order.

## What passing means

Imagine giving Seat 1 the best possible strategy against the other
players while they keep their strategies. How much more could Seat 1
earn per deal, averaged across the whole game? Now repeat for each other
seat. **Largest gain** takes the biggest of the three answers.

The goal here is **0.5% of the starting pot**, or 0.055 bb per deal.
Both methods met it. PDCFR+ bet 3 bb with these queens **75.254%** of
the time. PCFR+ did so **48.106%** of the time. That's a gap of
**27.15 percentage points**. These exact two queens occur just once in
1,081 hands (0.093%). Big changes on one hand can have very little effect on
the average.

## Tighten the goal

Choose **Tighten goal → Solve this goal** to try 0.05%. Choose either
of the other goals and run the pair again. You can revisit any finished
result until you restart or close the lesson.

| Goal | PDCFR+ bet | PCFR+ bet | Gap in points | Overall shift | Mean shift per hand |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.5% | 75.254% | 48.106% | 27.15 | 0.805% | 1.376% |
| 0.25% | 90.625% | 79.341% | 11.28 | 0.554% | 0.966% |
| 0.1% | 96.588% | 94.764% | 1.82 | 0.241% | 0.795% |
| 0.05% | 99.117% | 97.613% | 1.50 | 0.078% | 0.821% |

Only the first three number columns describe the 3 bb bet with Q♠ Q♥.
**Overall shift** measures the share of play that changes moves after
combining all hands. **Mean shift per hand** compares the moves for each
hand first. When one hand bets more often and another bets less often,
those differences can cancel out in the overall mix.

Look at the last two rows. The two methods agree more closely with the
queens, yet their average difference across hands **grows** a little.
Passing a tighter check doesn't guarantee closer play on every hand.

| Goal | PDCFR+ round | Largest gain | PCFR+ round | Largest gain |
| --- | ---: | ---: | ---: | ---: |
| 0.5% | 225 | 0.464% | 200 | 0.484% |
| 0.25% | 325 | 0.215% | 300 | 0.245% |
| 0.1% | 575 | 0.092% | 650 | 0.094% |
| 0.05% | 725 | 0.047% | 850 | 0.046% |

Each solve starts fresh, with up to 5,000 rounds, checks after the first
round and every 25 rounds, up to six workers and a 128 MiB solver budget.
Each stops when it passes. A solve with a time limit or a missed goal
can give different results. Check the gain and the round kept before
comparing strategies.

## Check the price of a different move

From the first result, choose **Edit this study**. You can change the
board, bet sizes or solver settings. **Cancel** returns to the lesson.
For a direct comparison, leave everything as it is.

1. Choose **Check setup → Use setup → Solve study**.
2. Choose **Explore hand → Compare methods**. Keep PCFR+ selected. Choose
   **Compare both** to run two fresh solves at the same decision.
3. Check that both methods met the goal. Compare the rounds and values,
   then choose **Compare actions → Compare hands**.
4. Press **⌘F**, enter `QsQh` and press Return. Try `QQ` to see all three
   pairs of queens that fit the board, or `AKs` for suited ace-king.

| Move | PDCFR+ play | PDCFR+ net | PCFR+ play | PCFR+ net |
| --- | ---: | ---: | ---: | ---: |
| Check | 22.758% | +14.0223 | 49.447% | +14.1884 |
| Bet 3 bb | 75.254% | +14.4075 | 48.106% | +14.4458 |
| All-in 17 bb | 1.988% | +13.4860 | 2.447% | +13.7312 |

**Net** is the expected change in your stack from the start of the study,
in bb. Pick one move now and use the same strategy from then on. Both
columns value the small bet highest. In the PCFR+ result, checking
still happens slightly more often than betting small. A frequent action
can have a lower estimated return while learning is still in progress.
The [GTO Wizard EV comparison guide](https://blog.gtowizard.com/how-to-leverage-gto-wizards-ev-comparison-tool/)
also explains why looking at the values of alternatives helps.

**In PDCFR+, copy PCFR+** asks a narrower question. Keep both opponents,
every later decision and all other hands as in the first solve. Use the
second solve’s mix with these queens only. For each move, multiply the
change in play probability by the **first** net value and add the results.
This loses **0.1070 bb** with the hand. Weight it by the chance of holding
those exact cards to get its **Impact**, about **−0.000099 bb** per deal
at this decision. Going the other direction gains **0.0720 bb** with
the hand. The prices differ because the surrounding strategies differ.

## Compare your own decision

In a three-way study, open **Explore hand**, follow the action and
choose **Compare methods**. Pick a second method. Both train from the start
of your study on the same tree and use the same ranges, board, fixed
actions and limits. The open solution stays available. Allow memory for
it alongside the comparison. If the two estimates don't fit, increase
**Memory** in the setup or use a smaller game.

After a bet or another card, the two strategies can arrive with different
hands. Read **Hand overlap** first. For each hand use the smaller share
in the two results, then sum those shares. **With the same hands** uses
those smaller weights and divides by the overlap. Each distance is half
the sum of absolute changes in action probabilities. A 10% change can
mean moving 10 percentage points from a check to a bet.

- **By play change** puts the most different mixes first. **By impact**
  sorts by the size of the first method’s weighted gain or loss.
  Searching filters the list and keeps the original weights.
- **Copy one decision** changes every shared hand at once. **Here**
  gives the effect at this decision. **Overall** includes the chance of
  the board and action history. Both use the source strategy's reach.
- If either strategy never gets here or there are no shared hands,
  try an earlier decision. There is no shared play to price. Fixed
  percentages and locked-out moves remain in effect.

These values describe unilateral changes in the entered tree. A
[recent multiplayer resolving paper](https://arxiv.org/abs/2611.25981)
explores conditions for bounding a different operation, updating a
subgame in a larger strategy. This comparison makes no such update.
See [how WSolver measures three-way results](cfr-research.md#what-the-three-way-river-taught-us)
and [how the nine methods compare](three-way.md#why-there-are-nine-choices).

## Repeat the experiment from a checkout

Make a temporary copy of the [all-hands study](../examples/three-study-wide.json).
The original example uses a 600-round limit. This command raises it to
5,000 for all four goals and leaves the original file untouched.

```sh
cargo build --locked --release --bin wsolver
out=$(mktemp -d)
for goal in 0.5 0.25 0.1 0.05
do
  sed -e 's/"rounds": 600/"rounds": 5000/' \
      -e "s/\"target_pct\": 0[.]5/\"target_pct\": $goal/" \
      examples/three-study-wide.json > "$out/setup-$goal.json"
  target/release/wsolver three-study "$out/setup-$goal.json" \
    --at 0 '3h Qc 9d Tc 5s' --versus pcfr-plus > "$out/result-$goal.json"
done
echo "$out"
```

Open a result and find `QsQh` in both `methods.runs[].decision.hands`
lists. Read `policy` in decision action order and `prices.after_bb` for
the corresponding returns. The changes for copying one hand are in
`methods.changes.shared.hands[].delta_bb`, first from PDCFR+ to PCFR+,
then in reverse. Probabilities, overlaps and distances use 0 to 1.
Gain targets and `worst_gain_pct_pot` are percentages.
