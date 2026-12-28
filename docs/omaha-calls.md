# Would you call with the same straight twice?

Press **Command K** and choose **Practice Omaha calls**. The first round
uses two hands in random order. Take a guess before reading on.

- Press **1** to fold or **2** to call. The answer shows the average chip
  difference. **Next question** deals the other hand.
- After answering, **Explain hand** ends practice and shows how your four
  cards affect the result. **Next hand** cycles through the chart.
- To change the problem first, choose **Find → Price an Omaha call** or
  **Equity → Omaha 4 → Price a call**. **Example** replaces that draft
  with the two hands below. Your Study stays unchanged.

## Why the queens hurt

The board is **2♣ 7♦ 9♥ J♠ Q♠**. Each of your hands uses **T♣ 8♣**
with **9♥ J♠ Q♠**. That's a queen-high straight. Omaha high always uses
exactly two of your cards and three from the board.

There were 100 chips in the pot. Your opponent bets 100. Calling costs
100 and would bring the pot to 300, so you need a **33.33% share**.
You get half the pot when you tie. Folding costs nothing more.

| Your four cards | Opposing hands ruled out | Win | Tie | Share | Call vs fold |
| --- | ---: | ---: | ---: | ---: | ---: |
| A♦ A♣ T♣ 8♣ | 4 of 7 | 28.57% | 14.29% | 35.71% | +7.14 chips |
| Q♥ Q♦ T♣ 8♣ | 5 of 7 | 0% | 20% | 10% | −70 chips |

**Choose Why this price?** Gold outlines show cards already in your hand.
Both hands rule out four bets. The difference is the opponent's set of queens,
**Q♥ Q♦ 3♦ 2♥**, which your straight beats. When you hold the two queens,
your opponent cannot have that hand. The remaining hands either tie you
with T♦ 8♦ or beat you with K♠ T♠.

With the aces, the three possible bets have weights 0.5 for the set, 0.25
for the tie and 1 for the higher straight. Your share is
`(0.5 + 0.25 / 2) / 1.75 = 5/14`. Your average gain from calling is
`300 × 5/14 − 100 = 50/7` chips. The display rounds the final amount.

Change **Bet to call** to **50**. Now you need 25% of 200. Keeping the
betting hands fixed, the two calls are worth **+21.43** and **−30**.
For a real opponent who bets different hands at that size, edit their
range too.

## Try your own hands

1. Enter five community cards under **River board**. Use **Pick cards**
   or paste text. `Tc`, `10c` and `T♣` all mean the ten of clubs.
2. Enter **Pot before bet** and **Bet to call** in the same units.
   Both must be positive. The wager can be at most the starting pot.
   Both players can cover it. There are no raises, side pots or rake.
3. In **Your hands**, separate four-card holdings with commas.
   In **Their hands after betting**, enter the opponent's range for this
   exact bet. A hand's weight combines how often it gets here and how
   often it bets. For example, a hand that reaches the river half as
   often and bets half the time has weight `0.25`.
4. Choose **Compare call and fold** for a chart or **Try blind** to
   answer first. With several hands, use **Find cards** to narrow the
   chart. `Tc8c` finds hands with both cards, in any order.
   **Clear** restores the whole list.

A hand without a weight counts as 1. Append a weight greater than 0 and at
most 1 after a colon, as in `QhQd2h3d:0.5`. For repeated holdings the
last entry wins. Hands that hit the board drop out. A caller that rules
out every bet shows as **Blocked** and has no price. If this happens
for every caller, change one range.

A single pattern can replace a whole range. `AcAd*` fills the other two
cards in all legal ways. You can fix up to three cards before the star.
With `*` on both sides, each seat has 178,365 hands off the board.
Each caller can meet 123,410 of those bets. This gives every betting
hand the same weight, a useful control when checking the math.

Practice picks up to five different supported hands with equal chances.
Your own weight does not change your decision once your four cards are known.
Your opponent's weights still matter. Both moves score when the absolute
difference is within 10⁻¹² of the wager. Return through **Find → Practice
Omaha calls** to continue a round in the same window. The app keeps no
practice history for this exercise.

## Export from the app

In Terminal, from the unzipped folder, run

```sh
./WSolver.app/Contents/MacOS/wsolver omaha-calls examples/omaha-calls.json
```

[The example file](../examples/omaha-calls.json) has the same seven bets.
Use `-` in place of the file to read a JSON object from standard input.
Supply all six fields, including `threads` from 1 to 64. Input is limited to
1 MiB. The output includes your private hands. A full chart takes about
37 MB of JSON.

`break_even_share`, `win`, `tie`, `loss` and `equity` are fractions.
Each row lists the caller's four cards, its weight, the sum of compatible
opponent weights and a `result`. A null result indicates no possible
opponent. `call_ev` is the unrounded change in chips from calling instead
of folding. The rows run from highest to lowest equity, then blocked hands.

## What this calculation answers

The chart prices a call against the betting hands you supplied. It makes
no prediction about how often an opponent should bet. To train both
players, use [Quick river](local-tools.md#price-an-omaha-bluff) or
[Explore streets](local-tools.md#explore-omaha-streets). Those tools have
their own limits on range size and available actions.

Rust callers can reuse `wsolver::equity::omaha::call::chart` with new
`Price` values. Use `Chart::detail` to inspect one caller at a time. See
[Mac timings](speed.md#four-card-omaha-call-charts) for the
[example benchmark](../examples/omaha_calls.rs).
